use crate::agent360_src::settings::constants::{GTM, HR};
use agent360_sdk::{AgentSettings, Result, project_source};

pub(crate) fn defaults() -> Result<AgentSettings> {
    Ok(AgentSettings::limits(
        project_source!("settings/agent-defaults.json"),
        &[GTM, HR],
        1..=8,
    )?
    .rules(project_source!("settings/agents.rs"))
    .studio(project_source!("settings/studio.json"))
    .examples(project_source!("fixtures/inputs.rs")))
}
