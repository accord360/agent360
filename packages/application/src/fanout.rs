//! Durable dynamic child batches and neutral outbound effects.
use crate::{Application, VerifiedCaller};
use agent360_core::{
    ChildOutcome, DeliveryInput, DeliveryOutcome, DeliveryRequest, DeliverySink, Error,
    FanOutInput, FanOutOptions, FanOutReport, Invocation, Result, RunStatus, RunStore, StateStore,
    TaskOutcome, telemetry::TraceContext,
};
use agent360_runtime::graph::GraphRun;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

fn encode<T: Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error(e.to_string()))
}
fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| Error(e.to_string()))
}
fn terminal(status: RunStatus) -> bool {
    matches!(
        status,
        RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled
    )
}
#[derive(Clone, Serialize, Deserialize)]
struct PlannedChild {
    key: String,
    id: String,
    input: Value,
}
#[derive(Clone, Serialize, Deserialize)]
struct Plan {
    parent: String,
    step: String,
    workflow: String,
    version: String,
    release: String,
    options: FanOutOptions,
    items: Vec<PlannedChild>,
    context: Invocation,
}
#[derive(Clone, Serialize, Deserialize)]
struct ChildRetry {
    parent: String,
    child: String,
    baseline_attempts: usize,
    requested_by: String,
    finished: bool,
}
/// Preserve original child IDs, payloads and actor when reading a frozen journal.
pub fn upgrade_fanout(
    key: &str,
    value: Value,
    retry: bool,
    runs: &std::collections::BTreeMap<String, GraphRun>,
    manifest: &[(&str, &str, &str)],
) -> Result<Value> {
    let invalid = || Error("child plan does not match its original execution".into());
    if retry {
        let row: ChildRetry = decode(value).map_err(|_| invalid())?;
        let child = runs.get(key).ok_or_else(invalid)?;
        if row.child != key
            || row.requested_by.is_empty()
            || !runs.contains_key(&row.parent)
            || child.context.parent_run.as_ref() != Some(&row.parent)
        {
            return Err(invalid());
        }
        return encode(row);
    }
    let row: Plan = decode(value).map_err(|_| invalid())?;
    let parent = runs.get(&row.parent).ok_or_else(invalid)?;
    if key != serde_json::to_string(&(&row.parent, &row.step)).map_err(|_| invalid())?
        || row.release != parent.release
        || row.context.application != parent.context.application
        || row.context.caller != parent.context.caller
        || row.context.release_pin != parent.context.release_pin
        || !manifest.contains(&(
            row.release.as_str(),
            row.workflow.as_str(),
            row.version.as_str(),
        ))
    {
        return Err(invalid());
    }
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for i in &row.items {
        if i.id.is_empty() || i.key.is_empty() || !ids.insert(&i.id) || !names.insert(&i.key) {
            return Err(invalid());
        }
        if let Some(child) = runs.get(&i.id)
            && (child.release != row.release
                || child.workflow != row.workflow
                || child.version != row.version
                || child.input != i.input
                || child.context.caller != row.context.caller
                || child.context.parent_run.as_ref() != Some(&row.parent)
                || child.context.parent_step.as_ref() != Some(&row.step)
                || child.context.release_pin != row.context.release_pin)
        {
            return Err(invalid());
        }
    }
    encode(row)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryRecord {
    pub request: DeliveryRequest,
    pub outcome: Option<DeliveryOutcome>,
}
impl<S: RunStore> Application<'_, S> {
    fn state(&self) -> Result<&dyn StateStore> {
        self.runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("checkpoint storage required".into()))
    }
    fn plan_scope(&self) -> String {
        format!("fanout:{}", self.settings.application)
    }
    fn plans(&self) -> Result<Vec<Plan>> {
        self.state()?
            .list(&self.plan_scope())?
            .into_iter()
            .map(|(_, v)| decode(v.value))
            .collect()
    }
    pub fn register_delivery_sink(
        &mut self,
        key: impl Into<String>,
        sink: Arc<dyn DeliverySink>,
    ) -> Result<()> {
        let key = key.into();
        if key.trim().is_empty() || self.delivery_sinks.contains_key(&key) {
            return Err(Error("blank or duplicate delivery sink".into()));
        }
        self.delivery_sinks.insert(key, sink);
        Ok(())
    }
    /// Root owner/operator authorization, also used by adapter inspection surfaces.
    pub fn inspect_run(&self, id: &str, caller: &VerifiedCaller) -> Result<GraphRun> {
        self.authorize(caller, crate::Operation::InspectRun(id.into()))?;
        let run = self.graph_run(id)?;
        let root = self.graph_run(run.context.control_root.as_deref().unwrap_or(id))?;
        if run.context.release_pin != root.context.release_pin
            || run.context.release_pin.as_ref().is_some_and(|pin| {
                pin.workspace != self.workspace || pin.application != self.application_name()
            })
        {
            return Err(Error("run not found in caller scope".into()));
        }
        if root.context.caller != caller.id() && !self.settings.operators.contains(caller.id()) {
            return Err(Error("run not found in caller scope".into()));
        }
        Ok(run)
    }
    pub(crate) fn messaging_child_statuses(
        &self,
        parent: &str,
        step: &str,
        caller: &VerifiedCaller,
    ) -> Result<Vec<RunStatus>> {
        self.inspect_run(parent, caller)?;
        let mut statuses = Vec::new();
        for plan in self
            .plans()?
            .into_iter()
            .filter(|p| p.parent == parent && p.step == step)
        {
            for item in plan.items {
                statuses.push(self.child_outcome(item)?.status);
            }
        }
        Ok(statuses)
    }
    pub fn child_runs(
        &self,
        parent: &str,
        caller: &VerifiedCaller,
        offset: usize,
        limit: usize,
    ) -> Result<FanOutReport> {
        self.inspect_run(parent, caller)?;
        if limit == 0 || limit > 128 {
            return Err(Error("child listing limit must be 1..=128".into()));
        }
        let mut children = vec![];
        let mut skipped = 0;
        for plan in self.plans()?.into_iter().filter(|p| p.parent == parent) {
            for child in plan.items {
                if skipped < offset {
                    skipped += 1;
                    continue;
                }
                if children.len() == limit {
                    return Ok(FanOutReport { children });
                }
                children.push(self.child_outcome(child)?);
            }
        }
        Ok(FanOutReport { children })
    }
    fn child_outcome(&self, item: PlannedChild) -> Result<ChildOutcome> {
        let saved = self.state()?.load(
            &format!("execution:{}", self.settings.application),
            &item.id,
        )?;
        let run: Option<GraphRun> = saved.map(|v| decode(v.value)).transpose()?;
        Ok(ChildOutcome {
            key: item.key,
            run_id: item.id,
            status: run.as_ref().map_or(RunStatus::Queued, |r| r.status),
            output: run.as_ref().and_then(|r| r.output.clone()),
            error: run.and_then(|r| r.error),
        })
    }
    pub(crate) fn is_fanout_child(&self, run: &GraphRun) -> Result<bool> {
        if run.context.parent_run.is_none() {
            return Ok(false);
        }
        Ok(self
            .plans()?
            .iter()
            .any(|p| p.items.iter().any(|c| c.id == run.id)))
    }
    pub(crate) fn fan_out(
        &self,
        workflow: &str,
        options: &FanOutOptions,
        input: Value,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        if !context.durable {
            return Err(Error("fan-out requires durable workflow execution".into()));
        }
        options.validate()?;
        let input: FanOutInput = decode(input)?;
        if input.items.len() > options.max_children {
            return Err(Error("fan-out batch limit exceeded".into()));
        }
        let release = self.execution_release(&context.run_id, context)?;
        let graph = self.workflow_at(workflow, &release, false)?;
        let mut keys = BTreeSet::new();
        for item in &input.items {
            if item.key.trim().is_empty() || !keys.insert(&item.key) {
                return Err(Error("fan-out keys must be unique and nonempty".into()));
            }
            graph.input.validate(&item.input)?;
        }
        // Charge each distinct planned child before publishing any dispatchable work.
        for item in &input.items {
            let mut edge = context.clone();
            edge.placement_path.push(item.key.clone());
            agent360_core::StepHost::reserve_call(
                self,
                &edge,
                &agent360_core::ComponentCall::Workflow {
                    key: workflow.into(),
                },
            )?;
        }
        let scope = self.plan_scope();
        let key = encode((&context.run_id, &context.step_id))?.to_string();
        let store = self.state()?;
        let proposed = Plan {
            parent: context.run_id.clone(),
            step: context.step_id.clone(),
            workflow: workflow.into(),
            version: graph.version.clone(),
            release,
            options: options.clone(),
            context: context.clone(),
            items: input
                .items
                .iter()
                .map(|i| PlannedChild {
                    key: i.key.clone(),
                    input: i.input.clone(),
                    id: TraceContext::fresh().trace_id,
                })
                .collect(),
        };
        if store.load(&scope, &key)?.is_none() {
            let result = store.compare_exchange(&scope, &key, None, encode(&proposed)?);
            if let Err(error) = result
                && store.load(&scope, &key)?.is_none()
            {
                return Err(error);
            }
        }
        let plan: Plan = decode(
            store
                .load(&scope, &key)?
                .ok_or_else(|| Error("missing fan-out plan".into()))?
                .value,
        )?;
        if plan.workflow != proposed.workflow
            || plan.version != proposed.version
            || plan.release != proposed.release
            || plan.options != proposed.options
            || plan.items.len() != proposed.items.len()
            || plan
                .items
                .iter()
                .zip(&proposed.items)
                .any(|(a, b)| a.key != b.key || a.input != b.input)
        {
            return Err(Error(
                "fan-out plan conflict: immutable target, release or inputs changed".into(),
            ));
        }
        self.materialize(&plan)?;
        let report = FanOutReport {
            children: plan
                .items
                .iter()
                .cloned()
                .map(|i| self.child_outcome(i))
                .collect::<Result<_>>()?,
        };
        if report.children.iter().any(|c| !terminal(c.status)) {
            return Ok(TaskOutcome::AwaitingChildren {
                child_runs: plan.items.iter().map(|c| c.id.clone()).collect(),
            });
        }
        let failed = report
            .children
            .iter()
            .any(|c| c.status != RunStatus::Succeeded);
        let output = encode(report)?;
        Ok(if failed {
            TaskOutcome::Failed {
                error: "fan-out children failed; inspect child outcomes".into(),
                output,
            }
        } else {
            TaskOutcome::Completed(output)
        })
    }
    fn materialize(&self, plan: &Plan) -> Result<()> {
        if self
            .workflow_at(&plan.workflow, &plan.release, false)?
            .version
            != plan.version
        {
            return Err(Error("fan-out release/workflow mismatch".into()));
        }
        for item in &plan.items {
            let parent = self.graph_run(&plan.parent)?;
            if self.stop_pending(&parent)? || parent.status == RunStatus::Cancelled {
                break;
            }
            let mut context = plan.context.clone();
            context.parent_run = Some(plan.parent.clone());
            context.parent_step = Some(plan.step.clone());
            self.enqueue_workflow_at(
                &plan.workflow,
                &item.id,
                item.input.clone(),
                context,
                &plan.release,
            )?;
        }
        Ok(())
    }
    fn resume_one(&self, run: GraphRun) -> Result<GraphRun> {
        let mut context = run.context;
        if context.workflow_stack.last() == Some(&run.workflow) {
            context.workflow_stack.pop();
        }
        self.run_workflow(&run.workflow, &run.id, run.input, context)
    }
    /// Single-process maintenance. Parents never occupy a worker while children execute.
    pub(crate) fn recover_fanouts(&self) -> Result<Vec<GraphRun>> {
        let _guard = self
            .fanout_lock
            .lock()
            .map_err(|_| Error("fan-out recovery lock poisoned".into()))?;
        let mut results = vec![];
        for (key, saved) in self.state()?.list(&self.retry_scope())? {
            let intent: ChildRetry = decode(saved.value)?;
            if !intent.finished
                && self.graph_run(&intent.parent)?.context.release_pin.as_ref()
                    == self.serving_release()
            {
                results.push(self.complete_retry(&key, saved.revision, intent)?);
            }
        }
        for plan in self.plans()? {
            let parent = self.graph_run(&plan.parent)?;
            if parent.context.release_pin.as_ref() != self.serving_release()
                || self.root_active(&parent)?
            {
                continue;
            }
            if terminal(parent.status)
                && plan
                    .items
                    .iter()
                    .all(|i| self.graph_run(&i.id).is_ok_and(|r| terminal(r.status)))
            {
                continue;
            }
            self.materialize(&plan)?;
            let stopped = self.stop_pending(&parent)? || parent.status == RunStatus::Cancelled;
            let mut pending = vec![];
            for item in &plan.items {
                if let Some(saved) = self.state()?.load(
                    &format!("execution:{}", self.settings.application),
                    &item.id,
                )? {
                    let run: GraphRun = decode(saved.value)?;
                    if self.ready_for_recovery(&run)? || (stopped && !terminal(run.status)) {
                        pending.push(run);
                    }
                }
            }
            for batch in pending.chunks(plan.options.concurrency) {
                let batch_results = std::thread::scope(|scope| {
                    let handles: Vec<_> = batch
                        .iter()
                        .cloned()
                        .map(|run| scope.spawn(move || self.resume_one(run)))
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| {
                            h.join()
                                .map_err(|_| Error("child worker panicked".into()))?
                        })
                        .collect::<Result<Vec<_>>>()
                })?;
                results.extend(batch_results);
            }
            let ready = plan
                .items
                .iter()
                .all(|i| self.graph_run(&i.id).is_ok_and(|r| terminal(r.status)));
            if !terminal(parent.status) && (ready || stopped) {
                results.push(self.resume_one(self.graph_run(&plan.parent)?)?);
            }
        }
        Ok(results)
    }
    pub(crate) fn root_active(&self, run: &GraphRun) -> Result<bool> {
        let root = run.context.control_root.as_deref().unwrap_or(&run.id);
        Ok(self
            .controls
            .lock()
            .map_err(|_| Error("run control lock poisoned".into()))?
            .contains_key(root))
    }
    pub(crate) fn ready_for_recovery(&self, run: &GraphRun) -> Result<bool> {
        if matches!(run.status, RunStatus::Queued | RunStatus::Running) {
            return Ok(true);
        }
        if !matches!(
            run.status,
            RunStatus::Paused | RunStatus::WaitingForApproval
        ) {
            return Ok(false);
        }
        if self.stop_pending(run)? {
            return Ok(true);
        }
        Ok(run.steps.values().any(|step| {
            step.output.is_none()
                && ((!step.pending_children.is_empty()
                    && step
                        .pending_children
                        .iter()
                        .all(|id| self.graph_run(id).is_ok_and(|child| terminal(child.status))))
                    || step.pending_child.as_ref().is_some_and(|id| {
                        self.graph_run(id).is_ok_and(|child| terminal(child.status))
                    })
                    || (step.pending_child.is_none()
                        && step.pending_children.is_empty()
                        && step.approval.as_ref().is_some_and(|a| a.decision.is_some())))
        }))
    }
    pub fn inspect_delivery(
        &self,
        key: &str,
        caller: &VerifiedCaller,
    ) -> Result<(u64, DeliveryRecord)> {
        let parts: (String, String, String) =
            serde_json::from_str(key).map_err(|_| Error("invalid delivery key".into()))?;
        self.inspect_run(&parts.0, caller)?;
        let saved = self
            .state()?
            .load(&self.delivery_scope(), key)?
            .ok_or_else(|| Error("delivery not found".into()))?;
        Ok((saved.revision, decode(saved.value)?))
    }
    pub fn retry_child(
        &self,
        parent: &str,
        child: &str,
        caller: &VerifiedCaller,
    ) -> Result<GraphRun> {
        let _guard = self
            .fanout_lock
            .lock()
            .map_err(|_| Error("fan-out recovery lock poisoned".into()))?;
        let parent_run = self.inspect_run(parent, caller)?;
        self.check_saved_release(&parent_run)?;
        self.plans()?
            .into_iter()
            .find(|p| p.parent == parent && p.items.iter().any(|c| c.id == child))
            .ok_or_else(|| Error("child not found under parent".into()))?;
        let root = self.graph_run(parent_run.context.control_root.as_deref().unwrap_or(parent))?;
        if root.status == RunStatus::Cancelled || self.stop_pending(&root)? {
            return Err(Error("root cancelled or deadline expired".into()));
        }
        let run = self.graph_run(child)?;
        if run.context.parent_run.as_deref() != Some(parent) || run.status != RunStatus::Failed {
            return Err(Error("only a linked failed child can be retried".into()));
        }
        self.authorize(
            caller,
            crate::Operation::RetryChild {
                parent: parent.into(),
                child: child.into(),
            },
        )?;
        self.check_delivery_retry(child)?;
        let scope = self.retry_scope();
        let saved = self.state()?.load(&scope, child)?;
        if let Some(saved) = &saved {
            let intent: ChildRetry = decode(saved.value.clone())?;
            if !intent.finished {
                return self.complete_retry(child, saved.revision, intent);
            }
        }
        let intent = ChildRetry {
            parent: parent.into(),
            child: child.into(),
            baseline_attempts: run.steps.values().map(|s| s.attempts).sum(),
            requested_by: caller.id().into(),
            finished: false,
        };
        let revision = self.state()?.compare_exchange(
            &scope,
            child,
            saved.map(|s| s.revision),
            encode(&intent)?,
        )?;
        self.complete_retry(child, revision, intent)
    }
    fn retry_scope(&self) -> String {
        format!("fanout_retry:{}", self.settings.application)
    }
    fn complete_retry(&self, key: &str, revision: u64, mut intent: ChildRetry) -> Result<GraphRun> {
        let parent = self.graph_run(&intent.parent)?;
        let root = self.graph_run(
            parent
                .context
                .control_root
                .as_deref()
                .unwrap_or(&intent.parent),
        )?;
        let stopped = root.status == RunStatus::Cancelled || self.stop_pending(&root)?;
        if !stopped {
            let child = self.graph_run(&intent.child)?;
            let attempts: usize = child.steps.values().map(|s| s.attempts).sum();
            if child.status == RunStatus::Failed && attempts == intent.baseline_attempts {
                self.check_delivery_retry(&intent.child)?;
                self.resume_one(child)?;
            } else if self.ready_for_recovery(&child)? {
                self.resume_one(child)?;
            }
        }
        let child = self.graph_run(&intent.child)?;
        if stopped || terminal(child.status) {
            let plan = self
                .plans()?
                .into_iter()
                .find(|p| p.parent == intent.parent && p.items.iter().any(|c| c.id == intent.child))
                .ok_or_else(|| Error("retry plan missing".into()))?;
            if !stopped
                && plan
                    .items
                    .iter()
                    .all(|c| self.graph_run(&c.id).is_ok_and(|r| terminal(r.status)))
            {
                self.resume_one(self.graph_run(&intent.parent)?)?;
            }
            intent.finished = true;
            self.state()?.compare_exchange(
                &self.retry_scope(),
                key,
                Some(revision),
                encode(&intent)?,
            )?;
        }
        self.graph_run(&intent.parent)
    }
    fn delivery_scope(&self) -> String {
        format!("delivery:{}", self.settings.application)
    }
    fn check_delivery_retry(&self, child: &str) -> Result<()> {
        for (_, saved) in self.state()?.list(&self.delivery_scope())? {
            let record: DeliveryRecord = decode(saved.value)?;
            let parts: (String, String, String) =
                serde_json::from_str(&record.request.idempotency_key)
                    .map_err(|e| Error(e.to_string()))?;
            if parts.0 == child {
                Self::eligible(&record.outcome)?;
            }
        }
        Ok(())
    }
    fn eligible(outcome: &Option<DeliveryOutcome>) -> Result<()> {
        match outcome {
            Some(DeliveryOutcome::Uncertain { .. }) => Err(Error(
                "delivery uncertain; operator reconciliation required".into(),
            )),
            Some(DeliveryOutcome::Rejected { .. }) => {
                Err(Error("delivery permanently rejected".into()))
            }
            Some(DeliveryOutcome::Retryable {
                retry_at_unix_ms: Some(at),
                ..
            }) if agent360_core::unix_time_ms() < *at => {
                Err(Error("delivery retry-after bound not reached".into()))
            }
            _ => Ok(()),
        }
    }
    /// Operator can record a verified receipt or a known-safe retry decision for uncertainty.
    pub fn reconcile_delivery(
        &self,
        key: &str,
        expected_revision: u64,
        outcome: DeliveryOutcome,
        operator: &VerifiedCaller,
    ) -> Result<()> {
        self.authorize(operator, crate::Operation::ReconcileDelivery(key.into()))?;
        if !self.settings.operators.contains(operator.id()) {
            return Err(Error("operator required".into()));
        }
        if !matches!(
            outcome,
            DeliveryOutcome::Delivered { .. } | DeliveryOutcome::Retryable { .. }
        ) {
            return Err(Error("reconcile to verified receipt or safe retry".into()));
        }
        let store = self.state()?;
        let saved = store
            .load(&self.delivery_scope(), key)?
            .ok_or_else(|| Error("delivery not found".into()))?;
        let mut record: DeliveryRecord = decode(saved.value)?;
        if !matches!(record.outcome, Some(DeliveryOutcome::Uncertain { .. })) {
            return Err(Error("delivery not uncertain".into()));
        }
        let parts: (String, String, String) =
            serde_json::from_str(key).map_err(|e| Error(e.to_string()))?;
        let run = self.graph_run(&parts.0)?;
        let transport_request =
            self.notification_request(&parts.2, &record.request, &run.context)?;
        self.delivery_sinks
            .get(&parts.2)
            .ok_or_else(|| Error("delivery sink missing".into()))?
            .reconcile(&transport_request, &outcome)?;
        record.outcome = Some(outcome);
        store.compare_exchange(
            &self.delivery_scope(),
            key,
            Some(expected_revision),
            encode(record)?,
        )?;
        Ok(())
    }
    pub(crate) fn deliver(
        &self,
        sink: &str,
        input: Value,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        if !context.durable {
            return Err(Error("delivery requires durable workflow".into()));
        }
        context.check_control()?;
        let input: DeliveryInput = decode(input)?;
        if input.recipient.trim().is_empty() {
            return Err(Error("delivery recipient required".into()));
        }
        let key = encode((&context.run_id, &context.step_id, sink))?.to_string();
        let request = DeliveryRequest {
            idempotency_key: key.clone(),
            recipient: input.recipient,
            content: input.content,
        };
        let scope = self.delivery_scope();
        let store = self.state()?;
        if store.load(&scope, &key)?.is_none() {
            store.compare_exchange(
                &scope,
                &key,
                None,
                encode(DeliveryRecord {
                    request: request.clone(),
                    outcome: None,
                })?,
            )?;
        }
        let saved = store
            .load(&scope, &key)?
            .ok_or_else(|| Error("delivery missing".into()))?;
        let mut record: DeliveryRecord = decode(saved.value)?;
        if record.request != request {
            return Err(Error("delivery identity conflict".into()));
        }
        Self::eligible(&record.outcome)?;
        let transport_request = self.notification_request(sink, &request, context)?;
        let outcome = if let Some(DeliveryOutcome::Delivered { receipt }) = record.outcome {
            DeliveryOutcome::Delivered { receipt }
        } else {
            self.delivery_sinks
                .get(sink)
                .ok_or_else(|| Error("sink not found".into()))?
                .send(&transport_request, context)
                .unwrap_or_else(|_| DeliveryOutcome::Uncertain {
                    message: "sink failed without a classified outcome".into(),
                })
        };
        record.outcome = Some(outcome.clone());
        store.compare_exchange(&scope, &key, Some(saved.revision), encode(record)?)?;
        self.record_notification(sink, &transport_request, &outcome, context)?;
        let output = encode(&outcome)?;
        Ok(match outcome {
            DeliveryOutcome::Delivered { .. } => TaskOutcome::Completed(output),
            DeliveryOutcome::Retryable { message, .. }
            | DeliveryOutcome::Rejected { message }
            | DeliveryOutcome::Uncertain { message } => TaskOutcome::Failed {
                error: message,
                output,
            },
        })
    }
}
