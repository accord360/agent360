//! Runtime lifecycle seam. Durable workers, leases and restart recovery are deferred.
use agent360_contracts::{
    Error, ModelProvider, Result, RunEvent, RunRecord, RunStatus, RunStore, SCHEMA_VERSION, Tool,
};
use agent360_sdk::Agent;

pub struct Runtime<S> {
    store: S,
}
impl<S: RunStore> Runtime<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }
    pub fn store(&self) -> &S {
        &self.store
    }
    /// Executes a fresh local run synchronously. IDs must be unique in this store.
    /// Only queued -> running -> succeeded/failed is implemented.
    pub fn run(
        &self,
        id: &str,
        agent: &Agent,
        provider: &dyn ModelProvider,
        tools: &[&dyn Tool],
        input: &str,
    ) -> Result<RunRecord> {
        let mut run = RunRecord {
            schema_version: SCHEMA_VERSION,
            id: id.into(),
            status: RunStatus::Queued,
            input: input.into(),
            output: None,
            error: None,
            events: vec![RunEvent {
                sequence: 1,
                status: RunStatus::Queued,
            }],
        };
        self.store.create(run.clone())?;
        self.transition(&mut run, RunStatus::Running)?;
        match agent360_harness::execute(agent, provider, tools, input) {
            Ok(output) => {
                run.output = Some(output);
                self.transition(&mut run, RunStatus::Succeeded)?;
            }
            Err(error) => {
                run.error = Some(error.to_string());
                self.transition(&mut run, RunStatus::Failed)?;
            }
        }
        Ok(run)
    }
    fn transition(&self, run: &mut RunRecord, status: RunStatus) -> Result<()> {
        if !matches!(
            (run.status, status),
            (RunStatus::Queued, RunStatus::Running)
                | (RunStatus::Running, RunStatus::Succeeded | RunStatus::Failed)
        ) {
            return Err(Error("unsupported lifecycle transition".into()));
        }
        let previous = run
            .events
            .last()
            .ok_or_else(|| Error("missing initial event".into()))?
            .sequence;
        run.status = status;
        run.events.push(RunEvent {
            sequence: previous + 1,
            status,
        });
        self.store.save(previous, run.clone())
    }
}
