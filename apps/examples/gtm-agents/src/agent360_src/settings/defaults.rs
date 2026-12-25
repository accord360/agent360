use agent360_sdk::{Error, ProjectResource, Result, SourceWriter, project_source};
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentDefaults {
    pub(crate) gtm: usize,
    pub(crate) hr: usize,
}
pub(crate) fn agent_defaults() -> Result<AgentDefaults> {
    let values: AgentDefaults = serde_json::from_str(include_str!("agent-defaults.json"))
        .map_err(|_| Error("invalid agent defaults".into()))?;
    if !(1..=8).contains(&values.gtm) || !(1..=8).contains(&values.hr) {
        return Err(Error("agent call limits must be within 1..=8".into()));
    }
    Ok(values)
}

/// Preserve typed JSON decoding and fail closed on competing declarations.
pub(crate) fn keyed<T: serde::de::DeserializeOwned>(
    input: &str,
) -> Result<std::collections::BTreeMap<String, T>> {
    let mut de = serde_json::Deserializer::from_str(input);
    let values = agent360_sdk::unique_source_map(&mut de)
        .map_err(|_| Error("invalid or duplicate project declaration".into()))?;
    de.end().map_err(|_| Error("trailing declaration".into()))?;
    Ok(values)
}
pub(crate) fn studio() -> Result<std::collections::BTreeMap<String, serde_json::Value>> {
    keyed(include_str!("studio.json")).map_err(|_| Error("invalid Studio source defaults".into()))
}

pub(crate) fn limits() -> ProjectResource {
    let rule = serde_json::json!({"type":"integer","minimum":1,"maximum":8});
    ProjectResource::new(
        "settings",
        "limits",
        project_source!("settings/agent-defaults.json"),
        serde_json::json!({"type":"object","properties":{"gtm":rule,"hr":rule}}),
    )
    .writer(SourceWriter::Json)
}
pub(crate) fn settings() -> ProjectResource {
    ProjectResource::new(
        "configuration",
        "defaults",
        project_source!("settings/studio.json"),
        serde_json::json!({}),
    )
    .writer(SourceWriter::Settings)
}
