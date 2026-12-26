//! Durable root-run control; requests do not race graph checkpoint revisions.
use crate::{Application, VerifiedCaller};
use agent360_core::{Error, Invocation, Result, RunStatus, RunStore, unix_time_ms};
use agent360_runtime::graph::GraphRun;

impl<S: RunStore> Application<'_, S> {
    pub(crate) fn prepare_control(&self, id: &str, context: &mut Invocation) -> Result<()> {
        let mut resuming = false;
        if !id.is_empty()
            && let Some(store) = self.runtime.store().state_store()
            && let Some(saved) =
                store.load(&format!("execution:{}", self.settings.application), id)?
        {
            let saved: GraphRun =
                serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
            context.deadline_unix_ms =
                earliest(context.deadline_unix_ms, saved.context.deadline_unix_ms);
            if self.git_linked() && !saved.context.caller.is_empty() {
                self.authorize(
                    &VerifiedCaller::new(&saved.context.caller)?,
                    crate::Operation::ResumeRun(id.to_owned()),
                )?;
            }
            resuming = true;
            if saved.release == self.settings.release
                && saved.context.composition_revision.is_some()
                && saved.context.composition_revision != self.composition_pin
            {
                return Err(Error("composition revision unavailable".into()));
            }
            context.composition_revision = saved.context.composition_revision;
            context.release_pin = saved.context.release_pin;
            context.config_generation = saved.context.config_generation;
            context.control_root = saved.context.control_root;
        }
        if self.git_linked() && !resuming && !id.is_empty() {
            if let Some(parent) = &context.parent_run {
                let saved = self.graph_run(parent)?;
                if saved.context.caller != context.caller
                    || saved.context.release_pin != context.release_pin
                {
                    return Err(crate::git::drift());
                }
                context.control_root = saved.context.control_root;
                resuming = true;
            } else {
                context.control_root = None;
            }
        }
        if let Some(pin) = &context.composition_revision {
            if self.composition_pin.as_ref() != Some(pin)
                && !resuming
                && (!context.durable
                    || self.execution_release(&context.run_id, context)? == self.settings.release)
            {
                return Err(Error("composition revision unavailable".into()));
            }
        } else if !resuming {
            context.composition_revision = self.composition_pin.clone();
        }
        self.admit_release(id, context, resuming)?;
        self.pin(context)?;
        if context.control_root.is_none() {
            context.control_root = Some(id.into());
            context.deadline_unix_ms = earliest(
                context.deadline_unix_ms,
                self.settings
                    .run_timeout_ms
                    .map(|ms| unix_time_ms().saturating_add(ms)),
            );
        }
        let mut control = context.control.clone().unwrap_or_default();
        control.deadline_unix_ms = earliest(control.deadline_unix_ms, context.deadline_unix_ms);
        context.deadline_unix_ms = control.deadline_unix_ms;
        context.control = Some(control);
        Ok(())
    }
    pub fn cancel_run(&self, id: &str, caller: &VerifiedCaller) -> Result<GraphRun> {
        let run = self.graph_run(id)?;
        if run.context.caller != caller.id() && !self.settings.operators.contains(caller.id()) {
            return Err(Error("run not found in caller scope".into()));
        }
        self.authorize(caller, crate::Operation::CancelRun(id.into()))?;
        if run.context.parent_run.is_some() {
            return Err(Error("cancel the root run instead of a child".into()));
        }
        if matches!(run.status, RunStatus::Succeeded | RunStatus::Cancelled) {
            return Ok(run);
        }
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("run control storage unavailable".into()))?;
        let scope = format!("run_cancellation:{}", self.settings.application);
        if store.load(&scope, id)?.is_none() {
            let result = store.compare_exchange(
                &scope,
                id,
                None,
                serde_json::json!({"requested_by":caller.id(), "at_unix_ms":unix_time_ms()}),
            );
            if let Err(error) = result
                && store.load(&scope, id)?.is_none()
            {
                return Err(error);
            }
        }
        let active = self
            .controls
            .lock()
            .map_err(|_| Error("run control lock poisoned".into()))?;
        if let Some((control, _)) = active.get(id) {
            control.cancel();
            return Ok(run);
        }
        drop(active);
        self.resume_workflow(id)
    }
    pub(crate) fn stop_pending(&self, run: &GraphRun) -> Result<bool> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("run control storage unavailable".into()))?;
        Ok(run.context.check_control().is_err()
            || store
                .load(
                    &format!("run_cancellation:{}", self.settings.application),
                    run.context.control_root.as_deref().unwrap_or(&run.id),
                )?
                .is_some())
    }
}
fn earliest(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        _ => a.or(b),
    }
}
