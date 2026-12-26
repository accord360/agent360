//! Independent executor lifecycle and checkpointed graph runtime. Opt-in worker leases live in durable.
use agent360_core::{
    Error, Executor, Result, RunEvent, RunRecord, RunStatus, RunStore, SCHEMA_VERSION,
};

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
    pub fn run(&self, id: &str, executor: &dyn Executor, input: &str) -> Result<RunRecord> {
        self.run_with_context(id, executor, input, agent360_core::Invocation::default())
    }
    pub fn run_with_context(
        &self,
        id: &str,
        executor: &dyn Executor,
        input: &str,
        mut context: agent360_core::Invocation,
    ) -> Result<RunRecord> {
        let mut signal = agent360_core::telemetry::Operation::start(agent360_core::telemetry::RUN);
        if let Some(pin) = &context.release_pin {
            signal.execution(pin, id);
        }
        let mut run = RunRecord {
            release_pin: context.release_pin.clone(),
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
        context.trace = Some(signal.context());
        context.run_id = id.into();
        match context
            .check_control()
            .and_then(|_| executor.execute_with_context(input, &context))
        {
            Ok(output) => {
                run.output = Some(output);
                if let Err(error) = context.check_control() {
                    run.error = Some(error.to_string());
                    self.transition(&mut run, RunStatus::Cancelled)?;
                } else {
                    self.transition(&mut run, RunStatus::Succeeded)?;
                }
            }
            Err(error) => {
                run.error = Some(error.to_string());
                self.transition(
                    &mut run,
                    if agent360_core::StopReason::from_error(&error).is_some() {
                        RunStatus::Cancelled
                    } else {
                        RunStatus::Failed
                    },
                )?;
            }
        }
        if run.status == RunStatus::Succeeded {
            signal.success();
        }
        Ok(run)
    }
    fn transition(&self, run: &mut RunRecord, status: RunStatus) -> Result<()> {
        if !matches!(
            (run.status, status),
            (RunStatus::Queued, RunStatus::Running)
                | (
                    RunStatus::Running,
                    RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled
                )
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

pub mod graph;

mod constants;

pub mod durable;
