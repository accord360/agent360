//! Explicit application integration. Remote definitions never choose a raw tool or agent.
use super::*;
use crate::{Application, Invocation};
use agent360_core::{RunStatus, RunStore};

impl Binding {
    /// Publish a trusted Agent360 workflow as a single effectful operation.
    /// Keep interactive waits in the outer definition. Unresolved native work requires reconciliation.
    pub fn graph<S: RunStore + 'static>(
        app: Arc<Application<'static, S>>,
        workflow: &str,
        input: Value,
        output: Value,
    ) -> Result<Self> {
        let graph = app.workflow(workflow)?;
        let version = agent360_core::catalog::git::digest(&(
            app.application_key(),
            &app.settings.release,
            graph.compile()?,
        ))?;
        let workflow = workflow.to_owned();
        Ok(Self::new(&version, input, output, false, move |v, c| {
            let id = agent360_core::catalog::git::digest(&(c.run, c.path, c.subject, &workflow))?;
            let context = Invocation {
                caller: c.subject.into(),
                deadline_unix_ms: Some(c.deadline_ms),
                ..Invocation::default()
            };
            let run = app.run_workflow(&workflow, &format!("workflow-{id}"), v, context)?;
            check(run.status == RunStatus::Succeeded)?;
            Ok(Outcome::Complete(run.output.ok_or_else(invalid)?))
        }))
    }
}
