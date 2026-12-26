//! Build-time ownership declarations, joined with the assembled application.
//! Only public schemas and file identities leave this module, never resolved values.
use crate::{Application, Error, Result};
use agent360_core::{RunStore, catalog::Manifest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SourceWriter {
    Markdown,
    Rust,
    Json,
    Settings,
    Trigger,
    RoutePair,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RouteSpan {
    pub line: u32,
    pub trigger: String,
    pub destination: String,
    pub workflow: String,
    pub choices: BTreeMap<String, String>,
}

/// Project-owned declarative resources supplement the executable registry.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub version: u32,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub schema: Value,
    pub writer: Option<SourceWriter>,
    pub read_only: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSources {
    #[serde(skip)]
    pub replacements: BTreeMap<String, String>,
    #[serde(skip)]
    pub route_spans: BTreeMap<String, RouteSpan>,
    /// Binds reviewed field values to the compiled settings input, never a host override.
    #[serde(skip)]
    pub reviewed_digest: Option<String>,
    pub version: u32,
    pub project: String,
    #[serde(deserialize_with = "unique_source_map")]
    pub components: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    #[serde(deserialize_with = "unique_source_map")]
    pub resources: BTreeMap<String, Resource>,
    #[serde(default)]
    #[serde(deserialize_with = "unique_source_map")]
    pub system: BTreeMap<String, String>,
    #[serde(default)]
    #[serde(deserialize_with = "unique_source_map")]
    pub writers: BTreeMap<String, SourceWriter>,
    #[serde(default)]
    #[serde(deserialize_with = "unique_source_map")]
    #[serde(skip_serializing)]
    pub digests: BTreeMap<String, String>,
    /// Additional links from runtime descriptors to authored resources.
    #[serde(
        default,
        deserialize_with = "unique_source_map",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub references: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SourceManifest {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub replacements: BTreeMap<String, String>,
    pub version: u32,
    pub project: String,
    pub index_digest: String,
    pub entries: BTreeMap<String, SourceEntry>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SourceEntry {
    /// Derived from the running policy, never an authorization for a particular request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_access: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair: Option<RouteSpan>,
    /// Stable presentation grouping shared by the CLI and Studio.
    pub section: &'static str,
    pub version: u32,
    pub writer: Option<SourceWriter>,
    pub read_only: Option<String>,
    pub schema: Value,
    pub dependencies: BTreeSet<String>,
    pub files: Vec<SourceFile>,
    pub registered: bool,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SourceFile {
    pub path: String,
    pub digest: String,
    pub owners: BTreeSet<String>,
}
fn invalid(key: &str) -> Error {
    Error(format!("invalid or unresolved project source: {key}"))
}
/// Canonical project-relative paths eligible for source ownership.
pub fn valid_source_path(p: &str) -> bool {
    let Some((stem, ext)) = p.rsplit_once('.') else {
        return false;
    };
    p.starts_with("src/agent360_src/")
        && matches!(ext, "md" | "json" | "rs")
        && stem.split('/').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
        && ![
            "secret",
            "credential",
            "password",
            "token",
            "private",
            "api_key",
            "api-key",
            "apikey",
            "passwd",
            "/sessions/",
            "/logs/",
            "/runs/",
            "/history/",
            "/runtime/",
            "/generated/",
        ]
        .iter()
        .any(|reserved| p.to_ascii_lowercase().contains(reserved))
}

/// Reject duplicate component identities instead of silently taking the last declaration.
pub fn unique_source_map<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    decoder: D,
) -> std::result::Result<BTreeMap<String, T>, D::Error> {
    struct Unique<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique source keys")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> std::result::Result<Self::Value, M::Error> {
            let mut values = BTreeMap::new();
            while let Some((k, v)) = map.next_entry()? {
                if values.insert(k, v).is_some() {
                    return Err(serde::de::Error::custom("duplicate source key"));
                }
            }
            Ok(values)
        }
    }
    decoder.deserialize_map(Unique(std::marker::PhantomData))
}
impl ProjectSources {
    /// Validate before any catalog reconciliation. Several registrations can share
    /// a file, but every registration has exactly one owning definition.
    pub fn manifest(&self, catalog: &Manifest) -> Result<SourceManifest> {
        let digest = |path: &str| {
            self.digests
                .get(path)
                .filter(|v| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit()))
                .cloned()
                .ok_or_else(|| invalid(path))
        };
        if self.version != 2 || self.project.is_empty() {
            return Err(invalid("version or project"));
        }
        let mut files = BTreeMap::<String, BTreeSet<String>>::new();
        for (key, paths) in &self.components {
            if paths.len() != 1
                || !valid_source_path(&paths[0])
                || self.system.contains_key(key)
                || !(catalog.contains_key(key) || self.resources.contains_key(key))
            {
                return Err(invalid(key));
            }
            files
                .entry(paths[0].clone())
                .or_default()
                .insert(key.clone());
        }
        if let Some(defaults) = self.resources.get("configuration/defaults")
            && defaults.writer == Some(SourceWriter::Settings)
            && let Some(paths) = self.components.get("configuration/defaults")
        {
            files
                .get_mut(&paths[0])
                .ok_or_else(|| invalid("configuration/defaults"))?
                .extend(defaults.references.iter().cloned());
        }
        for path in self.digests.keys() {
            if path != "studio.bindings.json" && !files.contains_key(path) {
                return Err(invalid(path));
            }
        }
        for (key, links) in &self.references {
            if !catalog.contains_key(key)
                || links.iter().any(|dep| !self.resources.contains_key(dep))
            {
                return Err(invalid(key));
            }
        }
        for key in self.writers.keys() {
            if !catalog.contains_key(key) || !self.components.contains_key(key) {
                return Err(invalid(key));
            }
        }
        for (key, reason) in &self.system {
            if !catalog.contains_key(key) || reason.trim().is_empty() {
                return Err(invalid(key));
            }
        }
        let mut entries = BTreeMap::new();
        for key in catalog.keys().chain(self.resources.keys()) {
            let Some((kind, id)) = key.split_once('/') else {
                return Err(invalid(key));
            };
            if id.is_empty()
                || kind.len() > 64
                || !kind.starts_with(|c: char| c.is_ascii_lowercase())
                || kind.is_empty()
                || !kind.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
            {
                return Err(invalid(key));
            }
            let registered = catalog.get(key);
            let (version, schema, dependencies, writer, reason) =
                match (registered, self.resources.get(key)) {
                    (Some(d), None) if d.key() == *key => (
                        1,
                        d.schema.clone(),
                        d.references.clone(),
                        self.writers.get(key).cloned(),
                        self.system.get(key).cloned(),
                    ),
                    (None, Some(r))
                        if r.version > 0 && !(r.writer.is_some() && r.read_only.is_some()) =>
                    {
                        (
                            r.version,
                            r.schema.clone(),
                            r.references.clone(),
                            r.writer.clone(),
                            r.read_only.clone(),
                        )
                    }
                    _ => return Err(invalid(key)),
                };
            if dependencies
                .iter()
                .any(|dep| !catalog.contains_key(dep) && !self.resources.contains_key(dep))
            {
                return Err(invalid(key));
            }
            let mut sources = vec![];
            if let Some(paths) = self.components.get(key) {
                let path = &paths[0];
                let valid = match writer {
                    Some(SourceWriter::Markdown) => kind == "prompt" && path.ends_with(".md"),
                    Some(SourceWriter::RoutePair) => {
                        kind == "route"
                            && path == "src/agent360_src/project.rs"
                            && self.route_spans.contains_key(key)
                    }
                    Some(SourceWriter::Rust) => path.ends_with(".rs"),
                    Some(SourceWriter::Settings) => path.ends_with("/settings/studio.json"),
                    Some(SourceWriter::Json | SourceWriter::Trigger) => path.ends_with(".json"),
                    None => true,
                };
                if !valid {
                    return Err(invalid(key));
                }
                sources.push(SourceFile {
                    path: path.clone(),
                    digest: digest(path)?,
                    owners: files[path].clone(),
                });
            } else if !self.system.contains_key(key) {
                return Err(invalid(key));
            }
            let read_only = if writer.is_none() {
                Some(
                    reason
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "No approved source writer".into()),
                )
            } else {
                None
            };
            if let Some(settings) = self.components.get("configuration/defaults")
                && files[&settings[0]].contains(key)
                && !sources.is_empty()
                && sources[0].path != settings[0]
            {
                sources.push(SourceFile {
                    path: settings[0].clone(),
                    digest: digest(&settings[0])?,
                    owners: files[&settings[0]].clone(),
                });
            }
            entries.insert(
                key.clone(),
                SourceEntry {
                    memory_access: None,
                    pair: self.route_spans.get(key).cloned(),
                    section: match kind {
                        _ if self.system.contains_key(key) => "system",
                        "registration" | "fixtures" | "recovery" | "step-schema"
                        | "application" | "step-definition" | "trigger-definition" => "system",
                        "settings" if id == "loader" => "system",
                        "settings" | "configuration" | "route" | "model" | "provider"
                        | "memory" | "prompt" | "binding" | "agent-tool" => "settings",
                        _ => "components",
                    },
                    version,
                    writer,
                    read_only,
                    schema,
                    dependencies: dependencies
                        .into_iter()
                        .chain(self.references.get(key).into_iter().flatten().cloned())
                        .collect(),
                    files: sources,
                    registered: registered.is_some(),
                },
            );
        }
        for (old, new) in &self.replacements {
            if entries.contains_key(old)
                || !catalog.contains_key(new)
                || !old.starts_with("workflow/")
                || !new.starts_with("tool/")
            {
                return Err(invalid(old));
            }
        }
        Ok(SourceManifest {
            replacements: self.replacements.clone(),
            version: 2,
            project: self.project.clone(),
            index_digest: digest("studio.bindings.json")?,
            entries,
        })
    }
}

impl<S: RunStore> Application<'_, S> {
    /// Build descriptors are independent of runtime overrides and executable grants.
    pub fn source_manifest(&self) -> Result<Option<SourceManifest>> {
        let Some(index) = &self.settings.project_sources else {
            return Ok(None);
        };
        self.validate_project_sources(index).map(Some)
    }
    /// Reconcile trusted build metadata against this exact executable catalog.
    pub fn validate_project_sources(&self, index: &ProjectSources) -> Result<SourceManifest> {
        if index.project != self.application_name() {
            return Err(invalid("application"));
        }
        let mut catalog = self.definitions();
        let mut index = index.clone();
        for (key, d) in &mut catalog {
            if d.kind == "model" {
                d.schema = json!({"type":"object","properties":{"model":{"type":"string","enum":self.studio_models(&d.id)}}});
            }
            if d.kind == "step-schema" && index.components.contains_key("configuration/defaults") {
                let settings = index
                    .components
                    .get("configuration/defaults")
                    .ok_or_else(|| invalid(key))?
                    .clone();
                if index.components.insert(key.clone(), settings).is_some() {
                    return Err(invalid(key));
                }
                if index
                    .resources
                    .get("configuration/defaults")
                    .is_some_and(|r| r.writer == Some(SourceWriter::Settings))
                {
                    index.writers.insert(key.clone(), SourceWriter::Settings);
                }
                d.references.extend(
                    self.step_schema_uses(key)
                        .into_iter()
                        .map(|(flow, node)| format!("step/{}", json!([flow, node]))),
                );
            }
            if matches!(d.kind.as_str(), "agent-tool" | "binding" | "surface-option") {
                let [agent, _]: [String; 2] =
                    serde_json::from_str(&d.id).map_err(|_| invalid(key))?;
                d.references.push(format!("agent/{agent}"));
            }
        }
        // A single settings file owns portable configuration. Never copy arbitrary
        // descriptor payloads (including prompts, transport config or runtime state).
        if let Some(defaults) = index.resources.get_mut("configuration/defaults")
            && defaults.writer == Some(SourceWriter::Settings)
        {
            let mut fields = BTreeMap::new();
            for (key, d) in &mut catalog {
                if !matches!(
                    d.kind.as_str(),
                    "agent" | "binding" | "agent-tool" | "model" | "step-schema"
                ) {
                    continue;
                }
                if d.kind == "agent" {
                    self.normalize_agent_settings(d);
                    d.schema["properties"]["name"] =
                        json!({"type":"string","minLength":1,"maxLength":128});
                }
                fields.insert(key.clone(), json!({"schema":d.schema,"default":d.config}));
                defaults.references.push(key.clone());
            }
            defaults.schema = json!({"type":"object","properties":fields});
        }
        let mut manifest = index.manifest(&catalog)?;
        for (key, entry) in &mut manifest.entries {
            let Some(agent) = key.strip_prefix("agent/") else {
                continue;
            };
            let Some(policy) = self.policy(agent) else {
                continue;
            };
            if let Some(facts) = policy.execution.facts.as_ref() {
                let eligible = facts
                    .names()
                    .filter(|name| policy.execution.tools.allows(name))
                    .collect::<Vec<_>>();
                entry.memory_access = Some(json!({"memory":facts.memory,"origin":"AgentMemory",
                    "allowed_by_policy":eligible,"authority_available":self.authorizer.is_some()&&self.memory.is_some(),
                    "requires_verified_thread":true,"permission_checked_per_call":true}));
            }
        }
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_duplicate_ownership() {
        let map = r#"{"version":2,"project":"test","components":{"skill/help":["src/agent360_src/skills/a.json"],"skill/help":["src/agent360_src/skills/b.json"]}}"#;
        assert!(serde_json::from_str::<ProjectSources>(map).is_err());
    }
    #[test]
    fn deterministic_shared_sources_and_closed_ownership() {
        let file = "src/agent360_src/skills/shared.json";
        let index:ProjectSources=serde_json::from_value(json!({
            "version":2,"project":"demo",
            "components":{"skill/check":[file],"sandbox/build":[file]},
            "resources":{"skill/check":{"version":1,"writer":"json","references":["sandbox/build"]},"sandbox/build":{"version":2}},
            "digests":{(file):"a".repeat(64),"studio.bindings.json":"b".repeat(64)}
        })).unwrap();
        let catalog = Manifest::new();
        let result = index.manifest(&catalog).unwrap();
        assert_eq!(result, index.manifest(&catalog).unwrap());
        assert_eq!(result.entries["skill/check"].files[0].owners.len(), 2);
        assert!(result.entries["sandbox/build"].read_only.is_some());
        for path in [
            vec![],
            vec![file, file],
            vec!["src/../settings.json"],
            vec!["src/agent360_src/secrets.json"],
        ] {
            let mut broken = index.clone();
            broken.components.insert(
                "skill/check".into(),
                path.into_iter().map(String::from).collect(),
            );
            assert!(broken.manifest(&catalog).is_err());
        }
        let mut broken = index.clone();
        broken.resources.remove("sandbox/build");
        assert!(broken.manifest(&catalog).is_err());
    }
}
