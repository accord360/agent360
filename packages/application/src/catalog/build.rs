//! Build from the compiled registry. Never read active versions or a checkout here.
use super::*;
use crate::{SourceManifest, SourceWriter};
use git::{Build, Candidate, Location, Membership, drift};
use std::collections::BTreeMap;

impl<S: RunStore> Application<'_, S> {
    /// Produce an artifact for independent review. This does not confer trust.
    pub fn git_candidate(&self, build: Build) -> Result<Candidate> {
        build.validate()?;
        let recorded = self
            .settings
            .project_sources
            .as_ref()
            .and_then(|s| s.reviewed_digest.as_ref())
            .ok_or_else(drift)?;
        if *recorded != git::digest(&self.settings.source_defaults)? {
            return Err(drift());
        }
        if build.application != self.application_name() {
            return Err(drift());
        }
        let sources = self.source_manifest()?.ok_or_else(drift)?;
        let mut defs = self.definitions();
        for d in defs.values_mut() {
            self.normalize_agent_settings(d)
        }
        self.validate_profiles(&defs)?;
        let result = project(build, sources, &defs, &self.settings.source_defaults)?;
        result.reference()?;
        Ok(result)
    }
}

fn project(
    build: Build,
    sources: SourceManifest,
    defs: &Manifest,
    overrides: &BTreeMap<String, Value>,
) -> Result<Candidate> {
    let mut components = Manifest::new();
    let mut locations = BTreeMap::new();
    let mapped = "configuration/defaults";
    let defaults = sources.entries.get(mapped);
    for (key, entry) in &sources.entries {
        let (kind, id) = key.split_once('/').ok_or_else(drift)?;
        let descriptor = defs.get(key);
        let mut values = descriptor.map_or_else(|| json!({}), |d| d.config.clone());
        // Materialized configuration/defaults carries editor defaults for all components.
        // Keep the values only on the owning definitions.
        let contract = if key == mapped {
            json!({"type":"object"})
        } else {
            entry.schema.clone()
        };
        let group = match kind {
            "step" => "placement",
            "step-definition" | "trigger-definition" => "definition",
            "route" | "binding" | "agent-tool" | "surface-option" => "relationship",
            "prompt" => "definition",
            _ if entry.section == "components" => "definition",
            _ => entry.section,
        };
        if kind == "application" {
            // A launcher timeout is an operational ceiling, not a portable default.
            values = json!({});
        }
        let mut fields = BTreeMap::new();
        let overridden = overrides.contains_key(key);
        if overridden
            && defaults.is_none_or(|d| {
                d.writer != Some(SourceWriter::Settings) || !d.dependencies.contains(key)
            })
        {
            return Err(drift());
        }
        for field in values.as_object().ok_or_else(drift)?.keys() {
            let (owner, origin) = if overridden {
                (mapped, "override")
            } else if kind == "agent"
                && field == "max_model_calls"
                && entry.dependencies.contains("settings/limits")
            {
                ("settings/limits", "default")
            } else {
                (key.as_str(), "default")
            };
            fields.insert(field, json!({"owner":owner,"origin":origin}));
        }
        // Placement topology belongs to its workflow, not the shared implementation.
        let mut placements = BTreeMap::new();
        if kind == "workflow" {
            for step in entry.dependencies.iter().filter(|k| k.starts_with("step/")) {
                let node = defs.get(step).ok_or_else(drift)?;
                let [workflow, placement]: [String; 2] =
                    serde_json::from_str(&node.id).map_err(|_| drift())?;
                if workflow != id {
                    return Err(drift());
                }
                placements.insert(placement,json!({"use":step,"targets":sources.entries[step].dependencies,
                    "approval":node.config["approval"],"effect":node.config["effect"],"next":node.config["next"]}));
            }
        }
        let schema = json!({"version":entry.version,"class":group,"contract":contract,
            "fields":fields,"placements":placements,"writer":entry.writer,"read_only":entry.read_only});
        components.insert(
            key.clone(),
            Descriptor {
                kind: kind.into(),
                id: id.into(),
                config: values,
                schema,
                references: entry.dependencies.iter().cloned().collect(),
            },
        );
        locations.insert(
            key.clone(),
            entry
                .files
                .iter()
                .map(|s| Location {
                    path: s.path.clone(),
                    digest: s.digest.clone(),
                    owners: s.owners.clone(),
                })
                .collect(),
        );
    }
    Ok(Candidate {
        build,
        components,
        membership: Membership {
            version: 1,
            source_index: sources.index_digest,
            sources: locations,
        },
    })
}
