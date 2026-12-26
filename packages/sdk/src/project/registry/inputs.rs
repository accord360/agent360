//! Shared authored inputs. A component can index the same trusted source as
//! another consumer, but cannot change its permissions or its contract.
use super::*;

impl ProjectBuilder {
    pub(crate) fn supporting(self, resource: ProjectResource) -> Result<Self> {
        let key = format!("{}/{}", resource.kind, resource.id);
        if let Some((_, entry)) = self.declarations.iter().find(|(k, _)| k == &key) {
            if let Definition::Resource(r) = &entry.value
                && r.source.path == resource.source.path
                && r.source.text == resource.source.text
                && r.schema == resource.schema
                && r.references == resource.references
                && r.writer == resource.writer
                && r.reason == resource.reason
            {
                return Ok(self);
            }
            return Err(Error(format!("conflicting shared input: {key}")));
        }
        Ok(self.resource(resource))
    }
}

/// Settings inputs shared by an explicit set of agent owners.
pub struct AgentSettings {
    pub(super) inputs: Vec<ProjectResource>,
    values: BTreeMap<String, usize>,
}
impl AgentSettings {
    pub fn limits(
        source: ProjectSource,
        agents: &[&str],
        allowed: std::ops::RangeInclusive<usize>,
    ) -> Result<Self> {
        let values: BTreeMap<String, usize> = serde_json::from_str(source.text)
            .map_err(|_| Error("invalid agent defaults".into()))?;
        if agents.is_empty()
            || allowed.is_empty()
            || *allowed.start() == 0
            || values.len() != agents.len()
            || values
                .iter()
                .any(|(id, n)| !agents.contains(&id.as_str()) || !allowed.contains(n))
        {
            return Err(Error(format!(
                "agent call limits must match declared agents and be within {}..={}",
                allowed.start(),
                allowed.end()
            )));
        }
        let properties=values.keys().map(|id|(id.clone(),serde_json::json!({"type":"integer","minimum":allowed.start(),"maximum":allowed.end()}))).collect::<BTreeMap<_,_>>();
        let resource = ProjectResource::new(
            "settings",
            "limits",
            source,
            serde_json::json!({"type":"object","properties":properties}),
        )
        .writer(SourceWriter::Json);
        Ok(Self {
            inputs: vec![resource],
            values,
        })
    }
    pub fn calls(&self, id: &str) -> Result<usize> {
        self.values
            .get(id)
            .copied()
            .ok_or_else(|| Error(format!("missing model call limit for agent/{id}")))
    }
    pub fn studio(mut self, source: ProjectSource) -> Self {
        self.inputs.push(
            ProjectResource::new("configuration", "defaults", source, serde_json::json!({}))
                .writer(SourceWriter::Settings),
        );
        self
    }
    pub fn examples(mut self, source: ProjectSource) -> Self {
        self.inputs.push(
            ProjectResource::new("fixtures", "inputs", source, serde_json::json!({}))
                .writer(SourceWriter::Rust),
        );
        self
    }
    pub fn rules(mut self, source: ProjectSource) -> Self {
        self.inputs.push(
            ProjectResource::new("settings", "agent-rules", source, serde_json::json!({}))
                .read_only("Reviewed agent settings constraints"),
        );
        self
    }
}
