use agent360_sdk::{AgentWorkspace, Configured, Result, mounted::Lifetime};
use std::time::Duration;

pub(crate) const ID: &str = "lead-reports";
#[agent360_sdk::workspace(name=ID)]
pub(crate) fn lead_reports() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .report_files(512, 1024)
        .lifetime(Lifetime::Run, Duration::from_secs(900))
        .build()
}
