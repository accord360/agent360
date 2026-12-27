use agent360_sdk::{LlmAgent, project_source};

#[agent360_sdk::agent(name = "reader")]
pub fn reader() -> LlmAgent {
    LlmAgent::new("Reader")
        .instructions(project_source!("agents/prompts/reader.md"))
        .model_profile("offline")
}
