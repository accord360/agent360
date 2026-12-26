use crate::constants::*;
use agent360_sdk::{ProjectAgent, project_source};

pub(crate) fn agent() -> ProjectAgent {
    ProjectAgent::new(
        HR,
        project_source!("agents/hr.rs"),
        project_source!("agents/prompts/hr.md"),
        HR_MODEL,
    )
    .memory("hr-memory")
    .surface(WEB)
    .message_flow(HR_FLOW)
}
