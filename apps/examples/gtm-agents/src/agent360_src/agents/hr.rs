use crate::{agent360_src::settings::agents::defaults, deployment::constants::*};
use agent360_sdk::{LlmAgent, Result, project_source};

#[agent360_sdk::agent(name = HR)]
pub(crate) fn hr() -> Result<LlmAgent> {
    Ok(LlmAgent::new("HR")
        .instructions(project_source!("agents/prompts/hr.md"))
        .model_profile(HR_MODEL)
        .settings(defaults()?)
        .test_model()
        .memory("hr-memory")
        .channels([WEB])
        .on_message(HR_FLOW))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{agent360_src::model_profiles::defaults::Models, deployment::project};
    #[test]
    fn hr_owns_prompt_memory_and_channels() -> Result<()> {
        let p = project(&Models::Fixture, false)?;
        let a = p.agent(HR)?;
        let agent = a.definition();
        assert_eq!(agent.instructions, include_str!("prompts/hr.md").trim_end());
        assert_eq!(agent.policy.surfaces, [WEB.into()].into());
        assert_eq!(agent.max_model_calls, defaults()?.calls(HR)?);
        assert_eq!(agent.policy.short_term_messages, 8);
        assert!(agent.policy.long_term.is_none());
        let sources = p.source_index()?;
        assert_eq!(
            sources.components["agent/hr"],
            ["src/agent360_src/agents/hr.rs"]
        );
        assert_eq!(sources.references["memory/hr"], ["memory-policy/hr-memory"]);
        assert!(!sources.references["agent/hr"].contains(&"processor/lead-qualification".into()));
        Ok(())
    }
}
