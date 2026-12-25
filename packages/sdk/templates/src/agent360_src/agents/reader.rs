use agent360_sdk::prelude::*;

pub fn agent() -> ProjectAgent {
    ProjectAgent::new(
        "reader",
        project_source!("agents/reader.rs"),
        project_source!("agents/prompts/reader.md"),
        "offline",
    )
}
