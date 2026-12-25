//! Portable trigger definitions and registrations. Connections stay in the host.
use agent360_sdk::{
    Error, ProjectResource, ProjectSource, ProjectTrigger, Result, SourceWriter, Trigger,
    project_source,
};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    #[serde(deserialize_with = "agent360_sdk::unique_source_map")]
    sources: BTreeMap<String, String>,
    retired: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Definition {
    Webhook,
    Cron { expression: String },
}

pub(crate) fn registrations() -> ProjectResource {
    ProjectResource::new(
        "registration",
        "triggers",
        project_source!("triggers/trigger-sources.json"),
        json!({}),
    )
    .writer(SourceWriter::Trigger)
}
pub(crate) fn destinations() -> ProjectResource {
    ProjectResource::new(
        "registration",
        "routes",
        project_source!("triggers/routes.json"),
        json!({}),
    )
    .writer(SourceWriter::Trigger)
}

/// Rust exports select the built-ins by stable ID. Studio can retire a built-in
/// or register a new JSON trigger without generating or executing Rust source.
pub(crate) struct Routes {
    active: BTreeMap<String, TriggerSettings>,
    retired: BTreeSet<String>,
    definitions: Vec<ProjectResource>,
}

pub(crate) struct TriggerSettings {
    id: String,
    definition: Definition,
    workflow: String,
    source: ProjectSource,
}
impl TriggerSettings {
    /// Both built-in modules and reviewed JSON additions use the same constructor.
    pub(crate) fn build(self) -> ProjectTrigger {
        ProjectTrigger {
            id: self.id,
            trigger: match self.definition {
                Definition::Webhook => Trigger::Webhook,
                Definition::Cron { expression } => Trigger::Cron { expression },
            },
            workflow: self.workflow,
            source: self.source,
            routes: project_source!("triggers/routes.json"),
        }
    }
}

impl Routes {
    pub(crate) fn settings(
        &mut self,
        id: &str,
        source: ProjectSource,
    ) -> Result<Option<TriggerSettings>> {
        self.definitions.push(
            ProjectResource::new("trigger-definition", id, source, json!({"type":"object"}))
                .writer(SourceWriter::Rust),
        );
        if self.retired.contains(id) {
            return Ok(None);
        }
        self.active
            .remove(id)
            .map(Some)
            .ok_or_else(|| Error(format!("missing trigger settings for {id}")))
    }

    pub(crate) fn finish(
        self,
        mut project: agent360_sdk::ProjectBuilder,
    ) -> agent360_sdk::ProjectBuilder {
        for definition in self.definitions {
            project = project.resource(definition);
        }
        project.triggers(self.active.into_values().map(TriggerSettings::build))
    }
}

pub(crate) fn load() -> Result<Routes> {
    let registrations: Index = serde_json::from_str(include_str!("trigger-sources.json"))
        .map_err(|_| Error("invalid trigger registrations".into()))?;
    let routes: BTreeMap<String, String> =
        crate::agent360_src::settings::defaults::keyed(include_str!("routes.json"))
            .map_err(|_| Error("invalid workflow routes".into()))?;

    let inputs: &[(&str, &str, &str)] = include!(concat!(env!("OUT_DIR"), "/trigger_inputs.rs"));
    if routes.keys().ne(registrations.sources.keys()) || routes.len() != inputs.len() {
        return Err(Error("unresolved trigger source or destination".into()));
    }
    let mut result = Vec::new();
    for &(id, path, raw) in inputs {
        if registrations.sources.get(id).map(String::as_str) != Some(path)
            || registrations.retired.contains(id)
            || id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error("invalid or retired trigger identity".into()));
        }
        let definition =
            serde_json::from_str(raw).map_err(|_| Error(format!("invalid trigger: {id}")))?;
        result.push(TriggerSettings {
            id: id.into(),
            definition,
            workflow: routes[id].clone(),
            source: ProjectSource::new(path, raw),
        });
    }
    Ok(Routes {
        active: result.into_iter().map(|t| (t.id.clone(), t)).collect(),
        retired: registrations.retired,
        definitions: Vec::new(),
    })
}
