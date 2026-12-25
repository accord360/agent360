use agent360_sdk::prelude::*;

pub fn agent() -> ProjectAgent {
    ProjectAgent::new(
        "analyst",
        project_source!("agents/analyst.rs"),
        project_source!("agents/prompts/analyst.md"),
        "offline",
    )
    .tool("double")
}
