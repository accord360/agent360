use super::{agents, models, tools};
use agent360_sdk::prelude::*;

pub fn project() -> Result<Project> {
    Project::builder("starter", project_source!("project.rs"))
        .model(
            "offline",
            models::offline::model(),
            project_source!("models/offline.rs"),
        )
        .tool(
            tools::double::double::register(),
            project_source!("tools/double.rs"),
        )
        .agent(agents::analyst::agent())
        .agent(agents::reader::agent())
        .build()
}
