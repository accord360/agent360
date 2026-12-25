use crate::{
    agent360_src::{models::gemini_flash::Models, processors::verified_follow_up},
    constants::*,
};
use agent360_sdk::{AgentContext, ProjectAgent, Result, project_source};

pub(crate) fn agent(models: &Models, limit: usize) -> ProjectAgent {
    ProjectAgent::new(
        GTM,
        project_source!("agents/gtm.rs"),
        project_source!("agents/prompts/gtm.md"),
        GTM_MODEL,
    )
    .display_name("GTM Bot")
    .memory("gtm-memory")
    .tool(QUALIFY_LEAD)
    .processor("lead-qualification")
    .uses("continuation", "verified-follow-up")
    .uses("policy", "replies")
    .uses("settings", "limits")
    .max_model_calls(limit)
    .model_call_ceiling(models.ceiling())
    .studio_models(models.alternatives())
    .test_model()
    .surface(WEB)
    .surface(SLACK)
    .on_message(GTM_FLOW, gtm::register)
}

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    if let Some(answer) = verified_follow_up::answer(&input, context.invocation) {
        context.invocation.check_control()?;
        return agent360_sdk::observe(agent360_sdk::telemetry::operation::POLICY, || Ok(answer));
    }
    context.complete(&input)
}
