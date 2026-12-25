use crate::{agent360_src::models::gemini_flash::Models, constants::*};
use agent360_sdk::{AgentContext, ProjectAgent, Result, project_source};

pub(crate) fn agent(models: &Models, limit: usize) -> ProjectAgent {
    ProjectAgent::new(
        HR,
        project_source!("agents/hr.rs"),
        project_source!("agents/prompts/hr.md"),
        HR_MODEL,
    )
    .memory("hr-memory")
    .uses("settings", "limits")
    .max_model_calls(limit)
    .model_call_ceiling(models.ceiling())
    .studio_models(models.alternatives())
    .test_model()
    .surface(WEB)
    .on_message(HR_FLOW, hr::register)
}

/// Answers employee HR questions.
#[agent360_sdk::agent]
pub(crate) fn hr(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}
