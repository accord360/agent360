//! A host adapter for at-least-once delivery of an existing workflow checkpoint.
use crate::{Application, Error, GraphRun, Operation, Result, VerifiedCaller};
use agent360_core::{RunStatus, RunStore, StateStore};

/// Keep this handle in the worker. A fresh claim invalidates earlier ones.
#[derive(Clone)]
pub struct DeliveryClaim {
    scope: String,
    id: String,
    caller: String,
    revision: u64,
    release: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingReview {
    pub run: String,
    pub step: String,
}

fn stale() -> Error {
    Error("stale or unauthorized scheduler delivery".into())
}

impl<S: RunStore> Application<'_, S> {
    fn scheduler_store(&self) -> Result<&dyn StateStore> {
        self.runtime
            .store()
            .state_store()
            .filter(|s| {
                let caps = s.capabilities();
                caps.persistent && caps.fenced_revisions
            })
            .ok_or_else(stale)
    }
    fn scheduler_run(&self, id: &str, caller: &VerifiedCaller) -> Result<GraphRun> {
        let run = self.inspect_run(id, caller)?;
        self.authorize(caller, Operation::ResumeRun(id.into()))?;
        self.check_saved_release(&run)?;
        if run.context.caller != caller.id()
            || run.release != self.settings.release
            || run.context.composition_revision != self.composition_pin
            || run.status == RunStatus::Running
        {
            return Err(stale());
        }
        Ok(run)
    }
    /// Claim only idle checkpoints. Never take over an effect in flight.
    pub fn claim_delivery(&self, id: &str, caller: &VerifiedCaller) -> Result<DeliveryClaim> {
        let scope = format!("execution:{}", self.settings.application);
        let store = self.scheduler_store()?;
        let row = store.load(&scope, id)?.ok_or_else(stale)?;
        let run = self.scheduler_run(id, caller)?;
        let revision = store.compare_exchange(&scope, id, Some(row.revision), row.value)?;
        Ok(DeliveryClaim {
            scope,
            id: id.into(),
            caller: caller.id().into(),
            revision,
            release: run.release,
        })
    }
    fn checked_delivery(&self, claim: &DeliveryClaim, caller: &VerifiedCaller) -> Result<GraphRun> {
        if claim.scope != format!("execution:{}", self.settings.application)
            || claim.caller != caller.id()
            || claim.release != self.settings.release
        {
            return Err(stale());
        }
        let run = self.scheduler_run(&claim.id, caller)?;
        if self
            .scheduler_store()?
            .load(&claim.scope, &claim.id)?
            .ok_or_else(stale)?
            .revision
            != claim.revision
        {
            return Err(stale());
        }
        Ok(run)
    }
    pub fn decide_delivery(
        &self,
        claim: &DeliveryClaim,
        caller: &VerifiedCaller,
        step: &str,
        allow: bool,
    ) -> Result<()> {
        self.checked_delivery(claim, caller)?;
        self.decide_checked(&claim.id, step, caller, allow, Some(claim.revision))
    }
    /// Commit an acknowledgment only for a terminal delivery. Redeliveries read the result.
    pub fn acknowledge_delivery(
        &self,
        claim: &DeliveryClaim,
        caller: &VerifiedCaller,
    ) -> Result<()> {
        let run = self.checked_delivery(claim, caller)?;
        if !matches!(
            run.status,
            RunStatus::Succeeded | RunStatus::Cancelled | RunStatus::Failed
        ) {
            return Err(stale());
        }
        let store = self.scheduler_store()?;
        let row = store.load(&claim.scope, &claim.id)?.ok_or_else(stale)?;
        store.compare_exchange(&claim.scope, &claim.id, Some(claim.revision), row.value)?;
        Ok(())
    }
    pub fn dispatch_claim(
        &self,
        claim: &DeliveryClaim,
        caller: &VerifiedCaller,
    ) -> Result<GraphRun> {
        let run = self.checked_delivery(claim, caller)?;
        if matches!(
            run.status,
            RunStatus::Succeeded | RunStatus::Cancelled | RunStatus::Failed
        ) {
            return Ok(run);
        }
        let mut ctx = run.context;
        if ctx.workflow_stack.last() == Some(&run.workflow) {
            ctx.workflow_stack.pop();
        }
        ctx.checkpoint_fence = Some((claim.id.clone(), claim.revision));
        self.run_workflow(&run.workflow, &run.id, run.input, ctx)
    }
    /// Follow only links in the authorized supervisor's checkpoint, including fan-out.
    pub fn pending_reviews(
        &self,
        root: &str,
        caller: &VerifiedCaller,
    ) -> Result<Vec<PendingReview>> {
        let mut stack = vec![(root.to_string(), None::<String>)];
        let mut seen = std::collections::BTreeSet::new();
        let mut result = Vec::new();
        while let Some((id, parent)) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if seen.len() > 4096 {
                return Err(stale());
            }
            let run = self.inspect_run(&id, caller)?;
            self.check_saved_release(&run)?;
            if run.context.parent_run != parent || run.context.caller != caller.id() {
                return Err(stale());
            }
            if !matches!(
                run.status,
                RunStatus::WaitingForApproval | RunStatus::Paused | RunStatus::WaitingForInput
            ) || self.stop_pending(&run)?
            {
                continue;
            }
            for (step, record) in run.steps {
                if record
                    .approval
                    .is_some_and(|a| a.reviewer == caller.id() && a.decision.is_none())
                {
                    result.push(PendingReview {
                        run: id.clone(),
                        step,
                    });
                }
                for child in record
                    .pending_child
                    .into_iter()
                    .chain(record.pending_children)
                {
                    stack.push((child, Some(id.clone())));
                }
            }
        }
        result.sort_by(|a, b| (&a.run, &a.step).cmp(&(&b.run, &b.step)));
        Ok(result)
    }
}
