use super::*;
use agent360_sdk::Executor;
use agent360_sdk::{
    AgentPhase, AgentProgress, Application, ApplicationConfig, Invocation, MemoryRunStore,
    ProgressSink, StorageServices,
};
use std::sync::Mutex;
#[derive(Default)]
struct Capture(Mutex<Vec<AgentPhase>>);
impl ProgressSink for Capture {
    fn emit(&self, event: AgentProgress) {
        self.0.lock().unwrap().push(event.phase);
    }
}
#[test]
fn annotated_main_agent_forwards_status_through_context_complete() -> Result<()> {
    let services = StorageServices::shared(Arc::new(MemoryRunStore::default()), false);
    let mut config: LaunchConfig = ApplicationConfig::new(services.run_store);
    config.conversation_store = services.conversation_store;
    config.memory_store = services.memory_store;
    configure(&mut config, false, ModelBinding::Fixture)?;
    let app = Application::from_config(config)?;
    let capture = Arc::new(Capture::default());
    let context = Invocation {
        progress: Some(capture.clone()),
        ..Default::default()
    };
    let report = app.get(GTM)?.execute_report(
        "Qualify Acme: 30 seats and USD 1200 monthly budget.",
        &context,
    );
    assert!(report.result?.contains("750"));
    let phases = capture.0.lock().unwrap();
    assert_eq!(phases.first(), Some(&AgentPhase::Started));
    assert!(phases.contains(&AgentPhase::ToolStarted));
    assert!(phases.contains(&AgentPhase::ToolSucceeded));
    assert!(phases.contains(&AgentPhase::PreparingResponse));
    assert_eq!(phases.last(), Some(&AgentPhase::Completed));
    Ok(())
}
