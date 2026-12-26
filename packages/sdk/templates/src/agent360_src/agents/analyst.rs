use agent360_sdk::{LlmAgent, project_source};

#[agent360_sdk::agent(name = "analyst")]
pub fn analyst() -> LlmAgent {
    LlmAgent::new("Analyst")
        .instructions(project_source!("agents/prompts/analyst.md"))
        .model_profile("offline")
        .tool("double")
}

#[test]
fn analyst_is_named() -> agent360_sdk::Result<()> {
    assert_eq!(analyst::definition()?.name, "analyst");
    Ok(())
}
