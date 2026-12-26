use crate::{agent360_src::processors::verified_follow_up, constants::*};
use agent360_sdk::{AgentContext, ProjectAgent, Result, project_source};

pub(crate) fn agent() -> ProjectAgent {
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
    .surface(WEB)
    .surface(SLACK)
    .on_message(GTM_FLOW, gtm::register)
}

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    // The only trusted assessment hand-off is the authorized intake node.
    let ctx = context.invocation;
    if ctx
        .workflow_stack
        .last()
        .is_some_and(|w| w == "lead-intake")
        && ctx.step_id.ends_with(":sales-review")
        && ctx.disabled_tools.contains(QUALIFY_LEAD)
        && ctx.conversation.is_none()
    {
        let assessment: crate::agent360_src::tools::Qualification = serde_json::from_str(&input)
            .map_err(|_| agent360_sdk::Error("invalid assessment hand-off".into()))?;
        return Ok(format!(
            "Verified GTM qualification: {}",
            serde_json::json!(assessment)
        ));
    }
    if let Some(answer) = verified_follow_up::answer(&input, context.invocation) {
        context.invocation.check_control()?;
        return agent360_sdk::observe(agent360_sdk::telemetry::operation::POLICY, || Ok(answer));
    }
    context.complete(&input)
}
