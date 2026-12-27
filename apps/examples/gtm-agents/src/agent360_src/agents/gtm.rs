use crate::agent360_src::processors::verified_follow_up;
use crate::agent360_src::tools::qualify_lead::Qualification;
use crate::{agent360_src::settings::agents::defaults, deployment::constants::*};
use agent360_sdk::{AgentContext, AgentRequest};
use agent360_sdk::{LlmAgent, Result, project_source};

#[agent360_sdk::agent(name = GTM)]
pub(crate) fn gtm() -> Result<LlmAgent> {
    Ok(LlmAgent::new("GTM Bot")
        .instructions(project_source!("agents/prompts/gtm.md"))
        .model_profile(GTM_MODEL)
        .approve_profile("flash-lite")
        .approve_profile("flash")
        .settings(defaults()?)
        .test_model()
        .memory("gtm-memory")
        .channels([WEB, SLACK])
        .description("Qualifies leads and recommends a sales follow-up.")
        .tool(QUALIFY_LEAD)
        .processor("lead-qualification")
        .continuation(
            "verified-follow-up",
            project_source!("processors/verified_follow_up.rs"),
            QUALIFY_LEAD,
        )
        .uses("policy", "replies")
        .handle(|message, ctx| respond(ctx.request(message)?, ctx))
        .on_message(GTM_FLOW))
}

fn respond(request: AgentRequest<Qualification>, context: &AgentContext<'_>) -> Result<String> {
    let input = match request {
        AgentRequest::Review(verified) => {
            return Ok(format!(
                "Verified GTM qualification: {}",
                serde_json::json!(verified.into_inner())
            ));
        }
        AgentRequest::Message(text) => text,
    };
    if let Some(answer) = verified_follow_up::answer(&input, context.invocation) {
        context.invocation.check_control()?;
        return agent360_sdk::observe(agent360_sdk::telemetry::operation::POLICY, || Ok(answer));
    }
    context.complete(&input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deployment::project;
    use agent360_sdk::ModelBinding;
    #[test]
    fn gtm_owns_prompt_memory_and_channels() -> Result<()> {
        let p = project(&ModelBinding::Fixture, false)?;
        let a = p.agent(GTM)?;
        let agent = a.definition();
        assert_eq!(
            agent.instructions,
            include_str!("prompts/gtm.md").trim_end()
        );
        assert_eq!(agent.policy.surfaces, [WEB.into(), SLACK.into()].into());
        assert_eq!(agent.max_model_calls, defaults()?.calls(GTM)?);
        assert_eq!(agent.policy.short_term_messages, 8);
        assert!(agent.policy.long_term.is_none());
        let sources = p.source_index()?;
        assert_eq!(
            sources.components["agent/gtm"],
            ["src/agent360_src/agents/gtm.rs"]
        );
        assert_eq!(
            sources.references["memory/gtm"],
            ["memory-policy/gtm-memory"]
        );
        assert!(sources.references["agent/gtm"].contains(&"processor/lead-qualification".into()));
        Ok(())
    }
}
