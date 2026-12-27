use crate::agent360_src::integrations::drafts::count_draft;
use crate::agent360_src::memory::hr_memory::hr_memory;
use crate::agent360_src::workspaces::draft_files::{COUNT, DRAFT_FILES, DRAFT_MOUNT};
use crate::{agent360_src::settings::agents::defaults, agent360_src::settings::constants::*};
use agent360_sdk::mounted::Files;
use agent360_sdk::{LlmAgent, Result, project_source};

#[agent360_sdk::agent(name = HR)]
pub(crate) fn hr() -> Result<LlmAgent> {
    Ok(LlmAgent::new("HR")
        .instructions(project_source!("agents/prompts/hr.md"))
        .model_profile("flash-lite")
        .approve_profile("flash")
        .settings(defaults()?)
        .test_model()
        .bind_memory(hr_memory::definition()?)
        .channels([WEB])
        .workspace(DRAFT_FILES, |r| {
            r.mount(DRAFT_MOUNT)
                .files([Files::Read, Files::ProposeWrite])
                .command(COUNT)
        })
        .workspace_command(
            "/word-count ",
            |draft, ctx, workspace| {
                ctx.invocation.check_control()?;
                count_draft(&draft, workspace.filesystem(), workspace.sandbox()?)
            },
            |message, ctx| ctx.complete(&message),
        )
        .on_message(HR_FLOW))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::integrations::inspection::project;
    use agent360_sdk::ModelBinding;
    #[test]
    fn hr_owns_prompt_memory_and_channels() -> Result<()> {
        let p = project(&ModelBinding::Fixture, false)?;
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
