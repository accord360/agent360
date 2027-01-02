//! Bounded graph execution with persisted outputs, explicit decisions and approvals.
use crate::constants;
use agent360_core::telemetry;
use agent360_core::{
    Contract, Error, GraphTask, Invocation, Result, RunStatus, StateStore, StepHost,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[path = "for_each.rs"]
mod for_each;
pub use for_each::{ForEach, Items};

type Router = dyn Fn(&Value) -> Result<Option<String>> + Send + Sync;
#[derive(Clone)]
pub enum Transition {
    ForEach(ForEach),
    End,
    Next(String),
    Route {
        allowed: Vec<String>,
        select: Arc<Router>,
    },
    Parallel {
        branches: BTreeMap<String, String>,
        join: String,
    },
}
#[derive(Clone, Serialize)]
pub enum Input {
    Root,
    Previous,
    Named(BTreeMap<String, String>),
}
pub use agent360_core::composition::Effect;
#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub version: String,
    pub task: Arc<dyn GraphTask>,
    pub input: Input,
    pub output: Contract,
    pub next: Transition,
    pub effect: Effect,
    pub reviewer: Option<String>,
}
#[derive(Clone)]
pub struct Graph {
    pub id: String,
    pub version: String,
    pub start: String,
    pub nodes: BTreeMap<String, Node>,
    pub input: Contract,
    pub output: Contract,
    pub max_steps: usize,
}
/// Data-only plan. Closure behavior is versioned by the host release and node version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionedPlan(Value);
impl Graph {
    pub fn compile(&self) -> Result<VersionedPlan> {
        self.validate()?;
        let nodes = self
            .nodes
            .values()
            .map(|n| {
                let next = match &n.next {
                    Transition::End => serde_json::json!(["end"]),
                    Transition::Next(id) => serde_json::json!(["next", id]),
                    Transition::Route { allowed, .. } => serde_json::json!(["route", allowed]),
                    Transition::Parallel { branches, join } => {
                        serde_json::json!(["parallel", branches, join])
                    }
                    Transition::ForEach(plan) => serde_json::json!(["each", plan]),
                };
                serde_json::json!([
                    n.id,
                    n.version,
                    n.input,
                    n.output.name,
                    next,
                    n.effect,
                    n.reviewer,
                    n.task.definition_id(),
                    n.task.boundary_types(),
                    n.task.parameter_limits(),
                    n.task.references(),
                    control(n)
                ])
            })
            .collect::<Vec<_>>();
        Ok(VersionedPlan(serde_json::json!([
            1,
            self.id,
            self.version,
            self.start,
            self.input.name,
            self.output.name,
            self.max_steps,
            nodes
        ])))
    }
}
mod boundaries;
pub use boundaries::{BoundaryStep, END_ID, START_ID, WorkflowBoundaries, boundary_definitions};
pub mod controls;
mod inspection;
pub use controls::{Control, control, control_definitions};
impl Graph {
    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty()
            || self.version.trim().is_empty()
            || self.max_steps == 0
            || !self.nodes.contains_key(&self.start)
        {
            return Err(Error("invalid graph identity, start or step limit".into()));
        }
        for (id, node) in &self.nodes {
            if id != &node.id || node.version.is_empty() {
                return Err(Error("invalid node identity/version".into()));
            }
            if node.task.tracks_model_attempt() && node.effect != Effect::Reconcile {
                return Err(Error("Call Agent requires reconciliation".into()));
            }
            if let Some((body, limit)) = node.task.repeat_limit()
                && (limit == 0
                    || limit > self.max_steps.saturating_sub(1) / 2
                    || !matches!(&node.next,Transition::Route{allowed,..} if allowed.len()==2 && allowed[0]==body && allowed[1]!=body)
                    || !matches!(self.nodes.get(body).map(|b|&b.next),Some(Transition::Next(target)) if target==id))
            {
                return Err(Error("invalid Iterate body or limit".into()));
            }
            controls::validate(self, node)?;
            let targets: Vec<&String> = match &node.next {
                Transition::ForEach(plan) => {
                    plan.validate(self, id)?;
                    vec![&plan.body, &plan.join]
                }
                Transition::End => vec![],
                Transition::Next(key) => vec![key],
                Transition::Route { allowed, .. } => allowed.iter().collect(),
                Transition::Parallel { branches, join } => {
                    if branches.is_empty() {
                        return Err(Error("parallel requires branches".into()));
                    }
                    let mut v: Vec<_> = branches.values().collect();
                    v.push(join);
                    v
                }
            };
            if targets.iter().any(|key| !self.nodes.contains_key(*key)) {
                return Err(Error(format!("unknown edge from {id}")));
            }
            if let Input::Named(names) = &node.input
                && names.values().any(|key| !self.nodes.contains_key(key))
            {
                return Err(Error("unknown named output".into()));
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Decision {
    Chosen {
        target: String,
        label: String,
    },
    ForEach(ForEach),
    CollectedError(String),
    End,
    Next(String),
    Parallel {
        branches: BTreeMap<String, String>,
        join: String,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub reviewer: String,
    pub action: Value,
    pub decision: Option<bool>,
    #[serde(default)]
    pub decided_by: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttemptRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_loops: Vec<agent360_core::AgentLoopRecord>,
    pub step: String,
    pub number: usize,
    pub input: Value,
    pub output: Option<Value>,
    pub error: Option<String>,
    pub outcome: String,
    pub started_unix_ms: u64,
    pub finished_unix_ms: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepRecord {
    pub node: String,
    pub version: String,
    pub input: Value,
    #[serde(default)]
    pub action: Value,
    pub output: Option<Value>,
    pub decision: Option<Decision>,
    pub status: String,
    pub attempts: usize,
    #[serde(default)]
    pub attempt_history: Vec<AttemptRecord>,
    pub order: usize,
    pub approval: Option<Approval>,
    #[serde(default)]
    pub pending_child: Option<String>,
    #[serde(default)]
    pub pending_children: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEvent {
    pub sequence: u64,
    pub step: String,
    pub status: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reconciliation {
    pub step: String,
    pub operator: String,
    pub output: Value,
    pub at_unix_ms: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphRun {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<VersionedPlan>,
    /// Time the run was first queued or started. Legacy checkpoints have no timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_ms: Option<u64>,
    /// First execution admission, excluding time spent queued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_ms: Option<u64>,
    /// Latest terminal outcome. Cleared if execution resumes after failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_ms: Option<u64>,
    #[serde(default)]
    pub stop_reason: Option<agent360_core::StopReason>,
    pub schema_version: u32,
    pub id: String,
    pub workflow: String,
    pub version: String,
    pub release: String,
    pub input: Value,
    pub output: Option<Value>,
    pub status: RunStatus,
    pub error: Option<String>,
    pub steps: BTreeMap<String, StepRecord>,
    pub events: Vec<GraphEvent>,
    pub context: Invocation,
    #[serde(default)]
    pub reconciliations: Vec<Reconciliation>,
}
struct Session<'a> {
    store: &'a dyn StateStore,
    scope: String,
    state: Mutex<(u64, GraphRun)>,
    trace: telemetry::Operation,
}
impl Session<'_> {
    fn check_control(&self) -> Result<()> {
        let run = self.snapshot();
        let root = run.context.control_root.as_deref().unwrap_or(&run.id);
        if self
            .store
            .load(
                &format!("run_cancellation:{}", run.context.application),
                root,
            )?
            .is_some()
        {
            if let Some(control) = &run.context.control {
                control.cancel();
            }
            return Err(agent360_core::StopReason::Cancelled.error());
        }
        run.context.check_control()
    }
    fn update<T>(&self, edit: impl FnOnce(&mut GraphRun) -> Result<T>) -> Result<T> {
        let mut signal = self.trace.child(telemetry::CHECKPOINT);
        let _scope = signal.enter_context();
        let mut guard = self
            .state
            .lock()
            .map_err(|_| Error("graph lock poisoned".into()))?;
        let mut run = guard.1.clone();
        let result = edit(&mut run)?;
        let value = serde_json::to_value(&run).map_err(|e| Error(e.to_string()))?;
        let revision = self
            .store
            .compare_exchange(&self.scope, &run.id, Some(guard.0), value)?;
        *guard = (revision, run);
        signal.success();
        Ok(result)
    }
    fn snapshot(&self) -> GraphRun {
        self.state.lock().expect("graph state lock").1.clone()
    }
}
fn event(run: &mut GraphRun, step: &str, status: &str) {
    run.events.push(GraphEvent {
        sequence: run.events.len() as u64 + 1,
        step: step.into(),
        status: status.into(),
    });
}
/// Graph state is one atomic snapshot, including pending action and continuation.
pub fn run_graph(
    graph: &Graph,
    store: &dyn StateStore,
    host: &dyn StepHost,
    release: &str,
    id: &str,
    input: Value,
    context: Invocation,
) -> Result<GraphRun> {
    let trace_key = telemetry::propagation_key(&context.application, id);
    let parent = if let Some(saved) = store.load(telemetry::TRACE_SCOPE, &trace_key)? {
        let saved: telemetry::TraceContext =
            serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
        if telemetry::TraceContext::parse(&saved.header()).is_none() {
            return Err(Error("invalid stored trace context".into()));
        }
        context
            .trace
            .clone()
            .filter(|c| {
                c.trace_id == saved.trace_id
                    && telemetry::TraceContext::parse(&c.header()).is_some()
            })
            .unwrap_or(saved)
    } else {
        // Queued invocations deliberately omit live context. Recover the trusted
        // parent from the same application's durable propagation records.
        let inherited = if let Some(parent_id) = context.parent_run.as_deref() {
            store
                .load(
                    telemetry::TRACE_SCOPE,
                    &telemetry::propagation_key(&context.application, parent_id),
                )?
                .and_then(|record| serde_json::from_value(record.value).ok())
        } else {
            None
        };
        let parent = context
            .trace
            .clone()
            .or(inherited)
            .filter(|trace| telemetry::TraceContext::parse(&trace.header()).is_some())
            .unwrap_or_else(telemetry::TraceContext::fresh);
        store.compare_exchange(
            telemetry::TRACE_SCOPE,
            &trace_key,
            None,
            serde_json::to_value(&parent).map_err(|e| Error(e.to_string()))?,
        )?;
        parent
    };
    let mut trace = telemetry::Operation::continue_from(telemetry::WORKFLOW, &parent);
    trace.identify(id, &[&graph.id]);
    if let Some(pin) = &context.release_pin {
        trace.execution(pin, id);
    }
    let _context = trace.enter_context();
    let plan = graph.compile()?;
    graph.input.validate(&input)?;
    let scope = format!("execution:{}", context.application);
    let progress = context.progress.clone();
    let control = context.control.clone();
    let checkpoint = store.load(&scope, id)?;
    if let Some((key, revision)) = &context.checkpoint_fence
        && (key != id || checkpoint.as_ref().map(|s| s.revision) != Some(*revision))
    {
        return Err(Error("stale scheduler delivery".into()));
    }
    let (revision, mut run) = if let Some(saved) = checkpoint {
        let run: GraphRun =
            serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
        if run.schema_version != 1
            || run.workflow != graph.id
            || run.version != graph.version
            || run.release != release
            || run.context.service_revision != context.service_revision
            || run.context.placement_path != context.placement_path
            || run.context.disabled_tools != context.disabled_tools
            || run.context.depth_remaining != context.depth_remaining
            || (run.context.composition_revision.is_some()
                && run.context.composition_revision != context.composition_revision)
            || run.context.release_pin != context.release_pin
            || run.context.release_graph != context.release_graph
            || run.input != input
            || run.context.caller != context.caller
            || run.context.user_id != context.user_id
            || run.context.conversation != context.conversation
            || run.context.addressed_agent != context.addressed_agent
        {
            return Err(Error(
                "incompatible workflow/release/input/caller for resume".into(),
            ));
        }
        if run.plan.as_ref().is_some_and(|p| p != &plan) {
            // Failed retries historically report a plan mismatch in the returned run.
            // Do not overwrite the recoverable checkpoint with that diagnostic.
            if run.status == RunStatus::Failed {
                return Ok(GraphRun {
                    error: Some("workflow plan changed".into()),
                    ..run
                });
            }
            return Err(Error("workflow plan changed".into()));
        }
        if matches!(
            run.status,
            RunStatus::Paused
                | RunStatus::WaitingForInput
                | RunStatus::WaitingForApproval
                | RunStatus::Failed
        ) {
            trace.identify(id, &["resume", &graph.id]);
        }
        (saved.revision, run)
    } else {
        let run = GraphRun {
            plan: Some(plan),
            created_ms: Some(unix_ms()),
            started_ms: None,
            ended_ms: None,
            schema_version: 1,
            id: id.into(),
            workflow: graph.id.clone(),
            version: graph.version.clone(),
            release: release.into(),
            input: input.clone(),
            output: None,
            status: RunStatus::Running,
            error: None,
            stop_reason: None,
            steps: BTreeMap::new(),
            events: vec![],
            context,
            reconciliations: vec![],
        };
        let rev = store.compare_exchange(
            &scope,
            id,
            None,
            serde_json::to_value(&run).map_err(|e| Error(e.to_string()))?,
        )?;
        (rev, run)
    };
    run.context.progress = progress;
    run.context.control = control.or_else(|| {
        Some(agent360_core::ExecutionControl::new(
            run.context.deadline_unix_ms,
        ))
    });
    if let Some(control) = &mut run.context.control {
        control.deadline_unix_ms = match (control.deadline_unix_ms, run.context.deadline_unix_ms) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
    if matches!(run.status, RunStatus::Succeeded | RunStatus::Cancelled) {
        trace.success();
        return Ok(run);
    }
    let mut session = Session {
        store,
        scope,
        state: Mutex::new((revision, run)),
        trace,
    };
    session.update(|run| {
        if run.status == RunStatus::Queued || (run.events.is_empty() && run.steps.is_empty()) {
            run.started_ms.get_or_insert_with(unix_ms);
        }
        run.ended_ms = None;
        run.status = RunStatus::Running;
        event(run, "", constants::RUNNING);
        Ok(())
    })?;
    let result = walk(graph, &session, host, &graph.start, "main", input, None);
    let result = match session.check_control() {
        Err(error) => Err(error),
        Ok(()) => result,
    };
    let result = result.and_then(|value| {
        session.check_control()?;
        if let Some(output) = &value {
            graph.output.validate(output)?;
        }
        Ok(value)
    });
    match result {
        Ok(Some(output)) => {
            session.update(|r| {
                r.output = Some(output);
                r.status = RunStatus::Succeeded;
                r.ended_ms = Some(unix_ms());
                r.error = None;
                event(r, "", constants::SUCCEEDED);
                Ok(())
            })?;
        }
        Ok(None) => {
            session.update(|r| {
                let children = r
                    .steps
                    .values()
                    .any(|s| !s.pending_children.is_empty() && s.output.is_none());
                let connecting = r
                    .steps
                    .values()
                    .any(|s| s.status == "waiting_for_connection");
                let input = r.steps.values().any(|s| s.status == "waiting_for_input");
                r.status = if input {
                    RunStatus::WaitingForInput
                } else if children || connecting {
                    RunStatus::Paused
                } else {
                    RunStatus::WaitingForApproval
                };
                event(
                    r,
                    "",
                    if input {
                        "waiting_for_input"
                    } else if connecting {
                        "waiting_for_connection"
                    } else if children {
                        "waiting_for_children"
                    } else {
                        "waiting_for_approval"
                    },
                );
                Ok(())
            })?;
        }
        Err(error) => {
            let committed = session.update(|r| {
                r.stop_reason = agent360_core::StopReason::from_error(&error);
                r.ended_ms = Some(unix_ms());
                r.status = if r.stop_reason.is_some() {
                    RunStatus::Cancelled
                } else {
                    RunStatus::Failed
                };
                r.error = Some(error.to_string());
                event(
                    r,
                    "",
                    if r.stop_reason.is_some() {
                        "cancelled"
                    } else {
                        constants::FAILED
                    },
                );
                Ok(())
            });
            if let Err(conflict) = committed {
                // A second worker may have acknowledged the same cancellation
                // while this worker was blocked in a producer or provider.
                let local = session.snapshot();
                if agent360_core::StopReason::from_error(&error).is_some()
                    && let Some(row) = store.load(&session.scope, &local.id)?
                    && let Ok(saved) = serde_json::from_value::<GraphRun>(row.value)
                    && saved.status == RunStatus::Cancelled
                    && saved.id == local.id
                    && saved.context.caller == local.context.caller
                    && saved.release == local.release
                {
                    session.trace.outcome(telemetry::CANCELLED);
                    return Ok(saved);
                }
                return Err(conflict);
            }
        }
    }
    let run = session.snapshot();
    session.trace.outcome(match run.status {
        RunStatus::Succeeded => telemetry::SUCCESS,
        RunStatus::WaitingForApproval | RunStatus::WaitingForInput | RunStatus::Paused => {
            telemetry::PAUSED
        }
        RunStatus::Cancelled => telemetry::CANCELLED,
        _ => telemetry::FAILURE,
    });
    Ok(run)
}
struct Stop<'a> {
    id: &'a str,
    collect: bool,
}
fn walk(
    graph: &Graph,
    session: &Session<'_>,
    host: &dyn StepHost,
    start: &str,
    prefix: &str,
    mut previous: Value,
    stop: Option<Stop<'_>>,
) -> Result<Option<Value>> {
    let mut barrier = false;
    let strict = stop
        .as_ref()
        .and_then(|s| graph.nodes.get(s.id))
        .and_then(control)
        .and_then(|c| {
            if let Control::Collect { retries } = c {
                Some(*retries)
            } else {
                None
            }
        });
    let mut current = start.to_owned();
    let mut index = 0;
    loop {
        session.check_control()?;
        let collect = stop.as_ref().is_some_and(|s| s.collect);
        if stop.as_ref().is_some_and(|s| s.id == current) {
            return Ok(Some(if collect {
                serde_json::json!({"output":previous})
            } else {
                previous
            }));
        }
        if index >= graph.max_steps {
            return Err(Error("graph transition limit exceeded".into()));
        }
        let mut step_signal = session.trace.child(telemetry::STEP);
        let _scope = step_signal.enter_context();
        let node = graph
            .nodes
            .get(&current)
            .ok_or_else(|| Error("unknown graph node".into()))?;
        let path = format!("{prefix}/{index}:{}", node.id);
        let snapshot = session.snapshot();
        step_signal.identify(&snapshot.id, &[&node.id]);
        let record = if let Some(record) = snapshot.steps.get(&path) {
            record.clone()
        } else {
            let input = match &node.input {
                Input::Root => snapshot.input.clone(),
                Input::Previous => previous.clone(),
                Input::Named(names) => {
                    let mut values = serde_json::Map::new();
                    for (alias, name) in names {
                        let output = previous
                            .get(name)
                            .cloned()
                            .or_else(|| {
                                snapshot
                                    .steps
                                    .iter()
                                    .filter(|(key, s)| {
                                        key.rsplit_once('/')
                                            .is_some_and(|(parent, _)| parent == prefix)
                                            && &s.node == name
                                            && s.output.is_some()
                                    })
                                    .map(|(_, s)| s)
                                    .max_by_key(|s| s.order)
                                    .and_then(|s| s.output.clone())
                            })
                            .ok_or_else(|| Error(format!("missing named output: {name}")))?;
                        values.insert(alias.clone(), output);
                    }
                    Value::Object(values)
                }
            };
            session.update(|r| {
                if r.steps.len() >= graph.max_steps {
                    return Err(Error("graph step limit exceeded".into()));
                }
                let record = StepRecord {
                    node: node.id.clone(),
                    version: node.version.clone(),
                    input: input.clone(),
                    action:serde_json::json!({"node":node.id,"version":node.version,"targets":node.task.references(),"arguments":input,"reviewer":node.reviewer,"effect":node.effect}),
                    output: None,
                    decision: None,
                    status: constants::READY.into(),
                    attempts: 0,
                    attempt_history: vec![],
                    order: r.steps.len(),
                    pending_child: None,
                    pending_children: vec![],
                    approval: node.reviewer.as_ref().map(|reviewer| Approval {
                        reviewer: reviewer.clone(),
                        action: serde_json::json!({"node":node.id,"version":node.version,"targets":node.task.references(),"arguments":input,"reviewer":node.reviewer,"effect":node.effect}),
                        decision: None,
                        decided_by: None,
                    }),
                };
                r.steps.insert(path.clone(), record.clone());
                event(r, &path, constants::READY);
                Ok(record)
            })?
        };
        if matches!(control(node), Some(Control::Collect { .. })) && !barrier {
            return Err(Error("Collect requires completed branches".into()));
        }
        barrier = false;
        if record.status == "preflight_exhausted" {
            return Err(Error("model preflight retry budget exhausted".into()));
        }
        if strict.is_some() && record.status == constants::FAILED {
            return Err(Error("required branch failed".into()));
        }
        let actual_action = serde_json::json!({"node":node.id,"version":node.version,"targets":node.task.references(),"arguments":record.input,"reviewer":node.reviewer,"effect":node.effect});
        if !record.action.is_null() && record.action != actual_action {
            return Err(Error("pending action changed during resume".into()));
        }
        if record.version != node.version {
            return Err(Error("step version changed during resume".into()));
        }
        if node.task.requires_review_proof()
            && record.status == constants::READY
            && record.attempts == 0
        {
            let mut ctx = snapshot.context.clone();
            ctx.step_id = path.clone();
            ctx.run_id = snapshot.id.clone();
            ctx.attempt = 0;
            if ctx.composition_revision.is_some() || ctx.service_revision.is_some() {
                ctx.placement_path
                    .push(format!("workflow/{}/{}", graph.id, node.id));
            }
            host.pin_review(&ctx, &record.input)?;
        }
        if let Some(approval) = &record.approval {
            match approval.decision {
                None => {
                    step_signal.outcome(telemetry::PAUSED);
                    return Ok(None);
                }
                Some(false) => return Err(Error("approval denied".into())),
                Some(true) => {}
            }
        }
        let (output, decision) = if let Some(decision) = record.decision {
            // A completed JSON null round-trips as None through Option<Value>.
            (record.output.unwrap_or(Value::Null), decision)
        } else {
            let mut context = session.snapshot().context;
            context.run_id = session.snapshot().id;
            context.step_id = path.clone();
            if context.composition_revision.is_some() || context.service_revision.is_some() {
                context
                    .placement_path
                    .push(format!("workflow/{}/{}", graph.id, node.id));
            }
            if context.service_revision.is_some() && !host.services_ready(&context)? {
                session.update(|r| {
                    let step = r
                        .steps
                        .get_mut(&path)
                        .ok_or_else(|| Error("missing step".into()))?;
                    if step.status == constants::RUNNING {
                        return Err(Error("interrupted action requires reconciliation".into()));
                    }
                    step.status = "waiting_for_connection".into();
                    event(r, &path, "waiting_for_connection");
                    Ok(())
                })?;
                return Ok(None);
            }
            if record.status == constants::RUNNING && node.effect == Effect::Reconcile {
                return Err(Error(format!(
                    "ambiguous effect requires reconciliation: {path}"
                )));
            }
            session.update(|r| {
                let step = r
                    .steps
                    .get_mut(&path)
                    .ok_or_else(|| Error("missing step".into()))?;
                step.status = constants::RUNNING.into();
                if let Some(previous) = step.attempt_history.last_mut()
                    && previous.outcome == constants::RUNNING
                {
                    previous.outcome = constants::INTERRUPTED.into();
                    previous.error = Some("execution ended before committing result".into());
                }
                step.attempts += 1;
                step.attempt_history.push(AttemptRecord {
                    span_id: Some(step_signal.context().span_id),
                    agent_loops: vec![],
                    step: path.clone(),
                    number: step.attempts,
                    input: step.input.clone(),
                    output: None,
                    error: None,
                    outcome: constants::RUNNING.into(),
                    started_unix_ms: unix_ms(),
                    finished_unix_ms: None,
                });
                event(r, &path, constants::RUNNING);
                Ok(())
            })?;
            session.check_control()?;
            context.attempt = session.snapshot().steps[&path].attempts as u32;
            step_signal.activity(
                &context.run_id,
                telemetry::Activity {
                    attempt: Some(context.attempt as usize),
                    ..Default::default()
                },
            );
            context.agent_loops = Some(Default::default());
            context.trace = Some(step_signal.context());
            context.waiting_connection = Default::default();
            context.waiting_input = Default::default();
            context.model_attempt = node.task.tracks_model_attempt().then(Default::default);
            let mut task_failed = false;
            let mut failure_output = None;
            let attempted_output = match host
                .validate_step(&graph.id, &node.id, "input_schema", &record.input, &context)
                .and_then(|()| {
                    context.step_parameters = host.step_parameters(
                        &graph.id,
                        &node.id,
                        &context,
                        node.task.parameter_limits(),
                    )?;
                    let result = node.task.execute(record.input, host, &context);
                    task_failed = result.is_err();
                    result
                }) {
                Ok(agent360_core::TaskOutcome::Completed(value)) => Ok(value),
                Ok(agent360_core::TaskOutcome::Awaiting { child_run }) => {
                    session.update(|r| {
                        let step = r
                            .steps
                            .get_mut(&path)
                            .ok_or_else(|| Error("missing step".into()))?;
                        step.pending_child = Some(child_run.clone());
                        step.status = constants::WAITING_FOR_CHILD.into();
                        if let Some(attempt) = step.attempt_history.last_mut() {
                            attempt.outcome = constants::PAUSED.into();
                            attempt.agent_loops = context.take_agent_loops();
                            attempt.finished_unix_ms = Some(unix_ms());
                        }
                        event(r, &path, constants::WAITING_FOR_CHILD);
                        Ok(())
                    })?;
                    step_signal.outcome(telemetry::PAUSED);
                    return Ok(None);
                }
                Ok(agent360_core::TaskOutcome::AwaitingChildren { child_runs }) => {
                    session.update(|r| {
                        let step = r
                            .steps
                            .get_mut(&path)
                            .ok_or_else(|| Error("missing step".into()))?;
                        step.pending_children = child_runs;
                        step.status = "waiting_for_children".into();
                        if let Some(attempt) = step.attempt_history.last_mut() {
                            attempt.outcome = constants::PAUSED.into();
                            attempt.agent_loops = context.take_agent_loops();
                            attempt.finished_unix_ms = Some(unix_ms());
                        }
                        event(r, &path, "waiting_for_children");
                        Ok(())
                    })?;
                    step_signal.outcome(telemetry::PAUSED);
                    return Ok(None);
                }
                Ok(agent360_core::TaskOutcome::Failed { error, output }) => {
                    failure_output = Some(output);
                    Err(Error(error))
                }
                Err(error) => Err(error),
            };
            let input = context
                .waiting_input
                .load(std::sync::atomic::Ordering::Acquire);
            if input
                || context
                    .waiting_connection
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                let waiting = if input {
                    "waiting_for_input"
                } else {
                    "waiting_for_connection"
                };
                session.update(|r| {
                    let step = r
                        .steps
                        .get_mut(&path)
                        .ok_or_else(|| Error("missing step".into()))?;
                    step.status = waiting.into();
                    if let Some(attempt) = step.attempt_history.last_mut() {
                        attempt.outcome = constants::PAUSED.into();
                        attempt.agent_loops = context.take_agent_loops();
                        attempt.finished_unix_ms = Some(unix_ms());
                    }
                    event(r, &path, waiting);
                    Ok(())
                })?;
                step_signal.outcome(telemetry::PAUSED);
                return Ok(None);
            }
            let classified_failure = failure_output.is_some();
            let concrete_output =
                failure_output.or_else(|| attempted_output.as_ref().ok().cloned());
            let attempted = attempted_output.and_then(|output| {
                node.output.validate(&output)?;
                host.validate_step(&graph.id, &node.id, "output_schema", &output, &context)?;
                let decision = choose(node, &output)?;
                Ok((output, decision))
            });
            let (output, decision) = match attempted {
                Ok(value) => value,
                Err(error) => {
                    // A transport failure is never evidence of non-dispatch.
                    // Only the first rejected preflight is eligible for another
                    // attempt, on explicit resume under the same run and plan.
                    let before_dispatch = task_failed
                        && node.task.retry_preflight()
                        && context
                            .model_attempt
                            .as_ref()
                            .is_some_and(|m| m.preflight_only())
                        && agent360_core::StopReason::from_error(&error).is_none();
                    let retry = task_failed
                        && node.effect == Effect::Pure
                        && control(node).is_none()
                        && strict.is_some_and(|n| context.attempt as usize <= n)
                        && agent360_core::StopReason::from_error(&error).is_none();
                    let capture = collect
                        && node.effect != Effect::Reconcile
                        && agent360_core::StopReason::from_error(&error).is_none();
                    session.update(|r| {
                        let step = r
                            .steps
                            .get_mut(&path)
                            .ok_or_else(|| Error("missing step".into()))?;
                        if capture {
                            step.decision = Some(Decision::CollectedError(error.to_string()));
                        }
                        if before_dispatch {
                            step.status = if context.attempt == 1 {
                                "preflight_rejected"
                            } else {
                                "preflight_exhausted"
                            }
                            .into();
                        } else if classified_failure
                            || capture
                            || (strict.is_some() && !retry && node.effect != Effect::Reconcile)
                        {
                            step.status = constants::FAILED.into();
                        }
                        if let Some(attempt) = step.attempt_history.last_mut() {
                            attempt.output = concrete_output.clone();
                            attempt.error = Some(error.to_string());
                            attempt.outcome = constants::FAILED.into();
                            attempt.agent_loops = context.take_agent_loops();
                            attempt.finished_unix_ms = Some(unix_ms());
                        }
                        event(r, &path, "attempt_failed");
                        if retry {
                            event(r, &path, "retry_pending");
                        }
                        Ok(())
                    })?;
                    if retry {
                        telemetry::metrics::retry(telemetry::STEP);
                        step_signal.outcome(telemetry::FAILURE);
                        continue;
                    }
                    if capture {
                        step_signal.outcome(telemetry::FAILURE);
                        return Ok(Some(serde_json::json!({"error":error.to_string()})));
                    }
                    return Err(error);
                }
            };
            session.update(|r| {
                let step = r
                    .steps
                    .get_mut(&path)
                    .ok_or_else(|| Error("missing step".into()))?;
                step.output = Some(output.clone());
                step.decision = Some(decision.clone());
                step.status = constants::COMPLETED.into();
                if let Some(attempt) = step.attempt_history.last_mut() {
                    attempt.output = Some(output.clone());
                    attempt.outcome = constants::SUCCEEDED.into();
                    attempt.agent_loops = context.take_agent_loops();
                    attempt.finished_unix_ms = Some(unix_ms());
                }
                event(r, &path, constants::COMPLETED);
                Ok(())
            })?;
            (output, decision)
        };
        session.check_control()?;
        match decision {
            Decision::CollectedError(error) => {
                if !collect {
                    return Err(Error("unexpected collected For Each error".into()));
                }
                step_signal.outcome(telemetry::FAILURE);
                return Ok(Some(serde_json::json!({"error":error})));
            }
            Decision::ForEach(plan) => {
                if !matches!(&node.next,Transition::ForEach(current) if current==&plan) {
                    return Err(Error("For Each plan changed during resume".into()));
                }
                let Some(result) = plan.run(graph, session, host, &path, output)? else {
                    step_signal.outcome(telemetry::PAUSED);
                    return Ok(None);
                };
                previous = result;
                current = plan.join;
            }
            Decision::End => {
                step_signal.success();
                return Ok(Some(output));
            }
            Decision::Chosen { target: next, .. } => {
                if !matches!(&node.next,Transition::Route{allowed,..} if allowed.contains(&next)) {
                    return Err(Error(
                        "recorded control target is no longer registered".into(),
                    ));
                }
                previous = output;
                current = next;
            }
            Decision::Next(next) => {
                if let Some((body, limit)) = node.task.repeat_limit() {
                    if !matches!(&node.next,Transition::Route{allowed,..} if allowed.contains(&next))
                    {
                        return Err(Error("Iterate plan changed during recovery".into()));
                    }
                    // Count persisted decisions, including the current one. A resumed
                    // execution never re-evaluates an earlier predicate or body.
                    if next == body
                        && session
                            .snapshot()
                            .steps
                            .values()
                            .filter(|r| {
                                r.node == node.id
                                    && matches!(&r.decision,Some(Decision::Next(id)) if id==body)
                            })
                            .count()
                            > limit
                    {
                        return Err(Error("Iterate exceeded its iteration limit".into()));
                    }
                }
                previous = output;
                current = next;
            }
            Decision::Parallel { branches, join } => {
                barrier = matches!(
                    graph.nodes.get(&join).and_then(control),
                    Some(Control::Collect { .. })
                );
                if !matches!(&node.next,Transition::Parallel{branches:b,join:j} if b==&branches&&j==&join)
                {
                    return Err(Error("Collect plan changed".into()));
                }
                let results = std::thread::scope(|scope| {
                    let handles: Vec<_> = branches
                        .iter()
                        .map(|(name, start)| {
                            let prefix = format!("{path}/{name}");
                            let input = output.clone();
                            let join = &join;
                            (
                                name.clone(),
                                scope.spawn(move || {
                                    walk(
                                        graph,
                                        session,
                                        host,
                                        start,
                                        &prefix,
                                        input,
                                        Some(Stop {
                                            id: join,
                                            collect: false,
                                        }),
                                    )
                                }),
                            )
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|(name, h)| {
                            Ok((
                                name,
                                h.join()
                                    .map_err(|_| Error("parallel branch panicked".into()))??,
                            ))
                        })
                        .collect::<Result<Vec<_>>>()
                })?;
                let mut joined = serde_json::Map::new();
                for (name, value) in results {
                    match value {
                        Some(value) => {
                            joined.insert(
                                if barrier {
                                    branches[&name].clone()
                                } else {
                                    name
                                },
                                value,
                            );
                        }
                        None => {
                            step_signal.outcome(telemetry::PAUSED);
                            return Ok(None);
                        }
                    }
                }
                previous = Value::Object(joined);
                current = join;
            }
        }
        step_signal.success();
        index += 1;
    }
}
/// Authorized decisions are CAS updates of the same checkpoint as the action.
pub fn decide(
    store: &dyn StateStore,
    application: &str,
    id: &str,
    step: &str,
    reviewer: &str,
    allow: bool,
) -> Result<()> {
    decide_as(store, application, id, step, reviewer, None, allow)
}

pub fn decide_as(
    store: &dyn StateStore,
    application: &str,
    id: &str,
    step: &str,
    reviewer: &str,
    canonical_user: Option<&str>,
    allow: bool,
) -> Result<()> {
    decide_checked(
        store,
        application,
        id,
        step,
        reviewer,
        canonical_user,
        (allow, None),
    )
}
pub fn decide_checked(
    store: &dyn StateStore,
    application: &str,
    id: &str,
    step: &str,
    reviewer: &str,
    canonical_user: Option<&str>,
    decision: (bool, Option<u64>),
) -> Result<()> {
    let (allow, expected) = decision;
    let parent = store
        .load(
            telemetry::TRACE_SCOPE,
            &telemetry::propagation_key(application, id),
        )?
        .map(|s| {
            serde_json::from_value::<telemetry::TraceContext>(s.value)
                .map_err(|e| Error(e.to_string()))
        })
        .transpose()?;
    let mut signal = parent
        .as_ref()
        .map(|p| telemetry::Operation::continue_from(telemetry::APPROVAL, p))
        .unwrap_or_else(|| telemetry::Operation::start(telemetry::APPROVAL));
    let scope = format!("execution:{application}");
    let saved = store
        .load(&scope, id)?
        .ok_or_else(|| Error("run not found".into()))?;
    let mut run: GraphRun =
        serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
    if expected.is_some_and(|rev| rev != saved.revision) {
        return Err(Error("stale scheduler delivery".into()));
    }
    if matches!(run.status, RunStatus::Succeeded | RunStatus::Cancelled)
        || run.context.check_control().is_err()
        || store
            .load(
                &format!("run_cancellation:{application}"),
                run.context.control_root.as_deref().unwrap_or(id),
            )?
            .is_some()
    {
        return Err(Error(
            "run is terminal or stopped; approval cannot proceed".into(),
        ));
    }
    let record = run
        .steps
        .get_mut(step)
        .ok_or_else(|| Error("approval step not found".into()))?;
    let approval = record
        .approval
        .as_mut()
        .ok_or_else(|| Error("step has no approval".into()))?;
    if approval.reviewer != reviewer || approval.decision.is_some() {
        return Err(Error("unauthorized or already resolved approval".into()));
    }
    approval.decision = Some(allow);
    approval.decided_by = canonical_user.map(str::to_owned);
    event(
        &mut run,
        step,
        if allow {
            constants::APPROVED
        } else {
            constants::DENIED
        },
    );
    store.compare_exchange(
        &scope,
        id,
        Some(saved.revision),
        serde_json::to_value(run).map_err(|e| Error(e.to_string()))?,
    )?;
    signal.success();
    Ok(())
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
fn choose(node: &Node, output: &Value) -> Result<Decision> {
    if let Some(c @ (Control::Conditional { .. } | Control::Switch { .. })) = control(node) {
        let (target, label) = c.select(output)?;
        return Ok(Decision::Chosen { target, label });
    }
    match &node.next {
        Transition::ForEach(plan) => Ok(Decision::ForEach(plan.clone())),
        Transition::End => Ok(Decision::End),
        Transition::Next(key) => Ok(Decision::Next(key.clone())),
        Transition::Route { allowed, select } => match select(output)? {
            None => Ok(Decision::End),
            Some(key) if allowed.contains(&key) => Ok(Decision::Next(key)),
            Some(_) => Err(Error("route selected an undeclared edge".into())),
        },
        Transition::Parallel { branches, join } => Ok(Decision::Parallel {
            branches: branches.clone(),
            join: join.clone(),
        }),
    }
}

pub struct ReconcileAction<'a> {
    pub application: &'a str,
    pub run_id: &'a str,
    pub step: &'a str,
    pub operator: &'a str,
    pub expected_action: Value,
    pub output: Value,
}
/// The host must authorize the operator before using this low-level reconciliation API.
pub fn reconcile(
    graph: &Graph,
    store: &dyn StateStore,
    decision: ReconcileAction<'_>,
) -> Result<()> {
    let trace_key = telemetry::propagation_key(decision.application, decision.run_id);
    let parent = store
        .load(telemetry::TRACE_SCOPE, &trace_key)?
        .and_then(|saved| serde_json::from_value::<telemetry::TraceContext>(saved.value).ok());
    let mut signal = parent
        .as_ref()
        .map(|p| telemetry::Operation::continue_from(telemetry::RECONCILIATION, p))
        .unwrap_or_else(|| telemetry::Operation::start(telemetry::RECONCILIATION));
    let scope = format!("execution:{}", decision.application);
    let saved = store
        .load(&scope, decision.run_id)?
        .ok_or_else(|| Error("run not found".into()))?;
    let mut run: GraphRun =
        serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
    if run.workflow != graph.id
        || run.version != graph.version
        || (run.plan.is_some() && run.plan.as_ref() != Some(&graph.compile()?))
    {
        return Err(Error("reconciliation graph version mismatch".into()));
    }
    let record = run
        .steps
        .get_mut(decision.step)
        .ok_or_else(|| Error("step not found".into()))?;
    let node = graph
        .nodes
        .get(&record.node)
        .ok_or_else(|| Error("node not found".into()))?;
    if record.status != constants::RUNNING
        || node.effect != Effect::Reconcile
        || record.action != decision.expected_action
        || record.output.is_some()
    {
        return Err(Error(
            "action is stale, completed or not awaiting reconciliation".into(),
        ));
    }
    if record
        .approval
        .as_ref()
        .is_some_and(|a| a.decision != Some(true))
    {
        return Err(Error("unapproved action cannot be reconciled".into()));
    }
    node.output.validate(&decision.output)?;
    record.decision = Some(choose(node, &decision.output)?);
    record.output = Some(decision.output.clone());
    record.status = constants::COMPLETED.into();
    run.reconciliations.push(Reconciliation {
        step: decision.step.into(),
        operator: decision.operator.into(),
        output: decision.output,
        at_unix_ms: unix_ms(),
    });
    event(&mut run, decision.step, constants::RECONCILED);
    store.compare_exchange(
        &scope,
        decision.run_id,
        Some(saved.revision),
        serde_json::to_value(run).map_err(|e| Error(e.to_string()))?,
    )?;
    signal.success();
    Ok(())
}

/// Direct graph execution uses transient checkpoints that are discarded on return.
pub fn execute_graph(
    graph: &Graph,
    host: &dyn StepHost,
    input: Value,
    mut context: Invocation,
) -> Result<GraphRun> {
    #[derive(Default)]
    struct Transient(Mutex<BTreeMap<(String, String), agent360_core::VersionedState>>);
    impl StateStore for Transient {
        fn load(&self, scope: &str, key: &str) -> Result<Option<agent360_core::VersionedState>> {
            Ok(self
                .0
                .lock()
                .map_err(|_| Error("transient state lock".into()))?
                .get(&(scope.into(), key.into()))
                .cloned())
        }
        fn compare_exchange(
            &self,
            scope: &str,
            key: &str,
            expected: Option<u64>,
            value: Value,
        ) -> Result<u64> {
            let mut map = self
                .0
                .lock()
                .map_err(|_| Error("transient state lock".into()))?;
            let pair = (scope.into(), key.into());
            if map.get(&pair).map(|s| s.revision) != expected {
                return Err(Error("stale state revision".into()));
            }
            let revision = expected.unwrap_or(0) + 1;
            map.insert(pair, agent360_core::VersionedState { revision, value });
            Ok(revision)
        }
    }
    context.durable = false;
    let id = telemetry::TraceContext::fresh().trace_id;
    run_graph(
        graph,
        &Transient::default(),
        host,
        "direct",
        &id,
        input,
        context,
    )
}

/// Persist accepted work before handing it to a worker; no task code runs here.
pub fn enqueue_graph(
    graph: &Graph,
    store: &dyn StateStore,
    release: &str,
    id: &str,
    input: Value,
    context: Invocation,
) -> Result<GraphRun> {
    let plan = graph.compile()?;
    graph.input.validate(&input)?;
    let scope = format!("execution:{}", context.application);
    if let Some(saved) = store.load(&scope, id)? {
        let run: GraphRun =
            serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
        if run.workflow != graph.id
            || run.plan.as_ref().is_some_and(|p| p != &plan)
            || run.version != graph.version
            || run.release != release
            || run.context.service_revision != context.service_revision
            || run.context.placement_path != context.placement_path
            || run.context.disabled_tools != context.disabled_tools
            || run.context.depth_remaining != context.depth_remaining
            || (run.context.composition_revision.is_some()
                && run.context.composition_revision != context.composition_revision)
            || run.context.release_pin != context.release_pin
            || run.context.release_graph != context.release_graph
            || run.input != input
            || run.context.caller != context.caller
            || run.context.conversation != context.conversation
        {
            return Err(Error("incompatible queued workflow".into()));
        }
        return Ok(run);
    }
    let run = GraphRun {
        plan: Some(plan),
        created_ms: Some(unix_ms()),
        started_ms: None,
        ended_ms: None,
        schema_version: 1,
        id: id.into(),
        workflow: graph.id.clone(),
        version: graph.version.clone(),
        release: release.into(),
        input,
        output: None,
        status: RunStatus::Queued,
        error: None,
        stop_reason: None,
        steps: BTreeMap::new(),
        events: vec![GraphEvent {
            sequence: 1,
            step: String::new(),
            status: "queued".into(),
        }],
        context,
        reconciliations: vec![],
    };
    store.compare_exchange(
        &scope,
        id,
        None,
        serde_json::to_value(&run).map_err(|e| Error(e.to_string()))?,
    )?;
    Ok(run)
}
