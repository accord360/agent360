//! Generate a compatibility mapping from authored definitions and the actual catalog.
use super::registry::Definition;
use crate::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
};

const INDEX: &str = "studio.bindings.json";
fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(output, "{byte:02x}").unwrap();
    }
    output
}
fn encode(sources: &ProjectSources) -> Result<Vec<u8>> {
    // Reviewed JSON trigger registries already enumerate the dynamic paths.
    // Keep those entries in the compiled manifest, without a second editable list.
    let mut map = sources.clone();
    if map.resources.contains_key("registration/triggers")
        && map.resources.contains_key("registration/routes")
    {
        for (key, writer) in &sources.writers {
            if *writer == SourceWriter::Trigger {
                map.components.remove(key);
                map.writers.remove(key);
                map.references.remove(key);
            }
        }
    }
    let mut bytes = serde_json::to_vec_pretty(&map).map_err(|e| Error(e.to_string()))?;
    bytes.push(b'\n');
    if bytes.len() > 65536 {
        return Err(Error(
            "generated project index exceeds the Studio limit".into(),
        ));
    }
    Ok(bytes)
}
fn owner(
    index: &mut ProjectSources,
    key: &str,
    source: ProjectSource,
    writer: Option<SourceWriter>,
) {
    index
        .components
        .insert(key.into(), vec![source.path.into()]);
    index
        .digests
        .entry(source.path.into())
        .or_insert_with(|| digest(source.text.as_bytes()));
    if let Some(writer) = writer {
        index.writers.insert(key.into(), writer);
    }
}

impl Project {
    // The macro supplies the compiled tokens and invocation line. Only the
    // canonical one-line form can be reviewed. Never guess from source text.
    fn route_span(&self, t: &ProjectTrigger) -> Option<RouteSpan> {
        let &(line, trigger, destination) = self.route_locations.get(t.id.as_str())?;
        let text = self
            .source
            .text
            .lines()
            .nth(line.checked_sub(1)? as usize)?;
        if text.trim() != format!("triggered_workflow({trigger} => {destination});") {
            return None;
        }
        let current = self.workflow(&t.workflow).ok()?;
        let mut choices = BTreeMap::<String, String>::new();
        let mut symbols = std::collections::BTreeSet::new();
        for flow in self.workflows() {
            if flow.input.name != current.input.name || flow.output.name != current.output.name {
                continue;
            }
            let Some(&symbol) = self.workflow_symbols.get(flow.id.as_str()) else {
                continue;
            };
            if !symbol
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !symbols.insert(symbol)
            {
                return None;
            }
            choices.insert(flow.id.clone(), symbol.into());
        }
        if choices.get(&t.workflow)?.as_str() != destination {
            return None;
        }
        Some(RouteSpan {
            line,
            trigger: trigger.into(),
            destination: destination.into(),
            workflow: t.workflow.clone(),
            choices,
        })
    }
    /// Derive evidence from compiled inputs. No checkout, credentials or external store is opened.
    pub fn source_index(&self) -> Result<ProjectSources> {
        let host = self.inspection_host()?;
        let catalog = host.application().definitions();
        let mut index = ProjectSources {
            replacements: Default::default(),
            route_spans: Default::default(),
            reviewed_digest: Some(git::digest(&self.reviewed_settings()?)?),
            version: 2,
            project: self.id.clone(),
            components: BTreeMap::new(),
            resources: BTreeMap::new(),
            writers: BTreeMap::new(),
            system: BTreeMap::new(),
            digests: BTreeMap::new(),
            references: BTreeMap::new(),
        };
        let defaults = self
            .declarations
            .get("configuration/defaults")
            .and_then(|d| match &d.value {
                Definition::Resource(r) if r.writer == Some(SourceWriter::Settings) => {
                    Some(d.source)
                }
                _ => None,
            });
        for (key, d) in &self.declarations {
            let mut resource = SourceResource {
                version: 1,
                schema: json!({"type":"object"}),
                references: vec![],
                writer: Some(SourceWriter::Rust),
                read_only: None,
            };
            match &d.value {
                Definition::Agent(agent) => {
                    let id = key.strip_prefix("agent/").unwrap();
                    index.references.insert(
                        format!("model/{id}"),
                        std::iter::once(&agent.model)
                            .chain(&agent.alternatives)
                            .map(|name| format!("model-choice/{name}"))
                            .collect(),
                    );
                    if let Some(memory) = &agent.memory {
                        index.references.insert(
                            format!("memory/{id}"),
                            vec![format!("memory-policy/{memory}")],
                        );
                    }
                    if !agent.processors.is_empty()
                        || !agent.resources.is_empty()
                        || agent.memory.is_some()
                    {
                        index.references.insert(
                            key.clone(),
                            agent
                                .processors
                                .iter()
                                .map(|p| format!("processor/{p}"))
                                .chain(agent.resources.iter().cloned())
                                .chain(
                                    agent
                                        .memory
                                        .iter()
                                        .map(|name| format!("memory-policy/{name}")),
                                )
                                .collect(),
                        );
                    }
                    owner(
                        &mut index,
                        &format!("prompt/{id}"),
                        agent.prompt,
                        Some(SourceWriter::Markdown),
                    );
                    if agent.network {
                        let model = &self.declarations[&format!("model-choice/{}", agent.model)];
                        owner(
                            &mut index,
                            &format!("provider/network-{id}"),
                            model.source,
                            Some(SourceWriter::Rust),
                        );
                    }
                    if agent.test_model {
                        let model = &self.declarations[&format!("model-choice/{}", agent.model)];
                        owner(
                            &mut index,
                            &format!("provider/{}", self.studio_provider_key(id, agent)),
                            model.source,
                            Some(SourceWriter::Rust),
                        );
                    }
                    if agent.route.is_some() {
                        owner(
                            &mut index,
                            &format!("route/{}", json!(["user-message", id])),
                            d.source,
                            Some(SourceWriter::Rust),
                        );
                    }
                    for kind in ["model", "memory"] {
                        if kind == "model"
                            && let Some(source) = defaults
                        {
                            owner(
                                &mut index,
                                &format!("model/{id}"),
                                source,
                                Some(SourceWriter::Settings),
                            );
                            continue;
                        }
                        owner(
                            &mut index,
                            &format!("{kind}/{id}"),
                            d.source,
                            Some(SourceWriter::Rust),
                        );
                    }
                    owner(&mut index, key, d.source, Some(SourceWriter::Rust));
                    continue;
                }
                Definition::Workflow(graph) => {
                    let mut resources = self
                        .workflow_resources
                        .get(key)
                        .cloned()
                        .unwrap_or_default();
                    for id in [START_ID, END_ID] {
                        if let Some(definition) = self.step_keys.get(id)
                            && !resources.contains(definition)
                        {
                            resources.push(definition.clone());
                        }
                    }
                    if !resources.is_empty() {
                        index.references.insert(key.clone(), resources);
                    }
                    owner(&mut index, key, d.source, Some(SourceWriter::Rust));
                    for node in graph.nodes.values() {
                        let placement = format!("step/{}", json!([graph.id, node.id]));
                        if let Some(uses) = self.workspace_usage.get(key) {
                            for u in uses.iter().filter(|u| u.step.as_ref() == Some(&node.id)) {
                                index
                                    .references
                                    .entry(placement.clone())
                                    .or_default()
                                    .extend(
                                        std::iter::once(u.workspace.clone())
                                            .chain(u.sandbox.clone()),
                                    );
                            }
                        }
                        let source = if let Some(shared) = super::registry::shared_step(node) {
                            let reference = self.step_keys[shared].clone();
                            let implementation = self.declarations[&reference].source;
                            index
                                .references
                                .entry(placement.clone())
                                .or_default()
                                .push(reference);
                            if super::registry::call_agent::operation(node).is_some() {
                                d.source
                            } else {
                                implementation
                            }
                        } else {
                            d.source
                        };
                        for call in node.task.references() {
                            let target = component_target(call);
                            if target.starts_with("function/")
                                || target.starts_with("step-definition/")
                            {
                                index
                                    .references
                                    .entry(placement.clone())
                                    .or_default()
                                    .push(target);
                            }
                        }
                        owner(&mut index, &placement, source, Some(SourceWriter::Rust));
                    }
                    continue;
                }
                Definition::Surface(_) | Definition::Tool(_) => {
                    owner(&mut index, key, d.source, Some(SourceWriter::Rust));
                    continue;
                }
                Definition::Notification(_, hook) => {
                    owner(&mut index, key, d.source, Some(SourceWriter::Rust));
                    let endpoint = self
                        .declarations
                        .get(&format!("trigger-definition/{}", hook.trigger));
                    owner(
                        &mut index,
                        &format!("trigger/{}", hook.trigger),
                        endpoint.map_or(d.source, |d| d.source),
                        Some(SourceWriter::Rust),
                    );
                    continue;
                }
                Definition::Trigger(t, inline) => {
                    let definition = format!("trigger-definition/{}", t.id);
                    if self.declarations.contains_key(&definition) {
                        index.references.insert(key.clone(), vec![definition]);
                    }
                    let route = format!("route/{}", json!([t.id, null]));
                    if *inline {
                        owner(&mut index, key, d.source, Some(SourceWriter::Rust));
                        let writer = self.route_span(t).map(|span| {
                            index.route_spans.insert(route.clone(), span);
                            SourceWriter::RoutePair
                        });
                        owner(&mut index, &route, t.routes, writer);
                    } else {
                        owner(&mut index, key, d.source, Some(SourceWriter::Trigger));
                        owner(&mut index, &route, t.routes, Some(SourceWriter::Trigger));
                    }
                    continue;
                }
                Definition::Storage(_, Some(plan)) => {
                    resource.schema = plan.schema()?;
                }
                Definition::Storage(storage, None) => {
                    let caps = storage.capabilities;
                    resource.schema = json!({"type":"object","properties":{"conversations":{"const":caps.conversations},"memory":{"const":caps.memory}}});
                    resource.writer = None;
                    resource.read_only = Some("Storage changes require a migration review".into());
                }
                Definition::Resource(r) => {
                    resource.schema = r.schema.clone();
                    if matches!(r.binding, Some(super::resources::Binding::Mounted(_))) {
                        let mut consumers = BTreeMap::new();
                        for (caller, uses) in &self.workspace_usage {
                            let filtered = uses
                                .iter()
                                .filter(|u| &u.workspace == key)
                                .collect::<Vec<_>>();
                            if !filtered.is_empty() {
                                consumers.insert(caller.clone(), json!(filtered));
                            }
                        }
                        for (caller, d) in &self.declarations {
                            if let Definition::Agent(a) = &d.value {
                                let mut views = a
                                    .sandbox_access
                                    .iter()
                                    .filter(|u| &u.workspace == key)
                                    .map(|u| json!(u))
                                    .collect::<Vec<_>>();
                                for (name, access) in &a.workspace_access {
                                    if &format!("workspace/{name}") == key {
                                        views.push(json!({"workspace":key,"access":access}));
                                    }
                                }
                                if !views.is_empty() {
                                    consumers.insert(caller.clone(), json!(views));
                                }
                            }
                        }
                        resource.schema["properties"]["consumers"] = json!({"const":consumers});
                    }
                    resource.references = r.references.clone();
                    resource.references.sort();
                    resource.references.dedup();
                    resource.writer = r.writer.clone();
                    if resource.writer.is_none() {
                        resource.read_only = Some(
                            r.reason
                                .clone()
                                .unwrap_or_else(|| "No approved source writer".into()),
                        );
                    }
                }
                Definition::Memory(memory) => {
                    resource.schema = memory.schema();
                    resource
                        .references
                        .push(format!("storage/{}", memory.storage));
                }
                Definition::Step(_, false)
                    if key
                        .strip_prefix("step-definition/")
                        .is_some_and(|id| self.extensions.text_steps.contains(id)) =>
                {
                    resource.schema["x-agent360-pure-text-step"] = json!(true);
                }
                Definition::Step(id, true) if matches!(id.as_str(), START_ID | END_ID) => {
                    resource.writer = None;
                    resource.read_only = Some("The SDK supplies this workflow boundary.".into());
                }
                Definition::Step(_, true) if key == "step-definition/generate-response" => {
                    resource.writer = None;
                    resource.read_only =
                        Some("SDK Call Agent. Edit the placement in its workflow.".into());
                }
                Definition::Model(_) | Definition::InactiveProfile => {
                    if self.alternate_profiles.contains(key) {
                        resource.schema["x-agent360-alternate-only"] = json!(true);
                    }
                    if let Some(sources) = self.profile_inputs.get(key) {
                        resource.references.clone_from(sources);
                    }
                }
                Definition::Step(..)
                | Definition::Processor(_)
                | Definition::ModelProcessor(_)
                | Definition::ReplyPolicy(_) => {}
            }
            owner(&mut index, key, d.source, None);
            index.resources.insert(key.clone(), resource);
        }
        let unrestricted = !self
            .declarations
            .values()
            .any(|d| matches!(d.value, Definition::Trigger(_, true)));
        owner(
            &mut index,
            &format!("application/{}", self.id),
            self.source,
            unrestricted.then_some(SourceWriter::Rust),
        );
        // The registry owns synthetic chat workflows. Never guess an owner for a new kind.
        for (key, d) in &catalog {
            if index.components.contains_key(key) {
                continue;
            }
            let reason = match d.kind.as_str() {
                "agent-tool" | "binding" => {
                    let [agent, target]: [String; 2] = serde_json::from_str(&d.id)
                        .map_err(|_| Error(format!("invalid relationship {key}")))?;
                    if d.kind == "agent-tool" || target != crate::host::LOCAL {
                        if let Some(source) = defaults {
                            owner(&mut index, key, source, Some(SourceWriter::Settings));
                            continue;
                        }
                        let source = self.declarations[&format!("agent/{agent}")].source;
                        owner(&mut index, key, source, Some(SourceWriter::Rust));
                        continue;
                    }
                    "SDK local chat binding"
                }
                "step-schema" if index.components.contains_key("configuration/defaults") => {
                    continue;
                }
                "step-schema" => "Derived from the compiled step contract",
                "trigger" if d.id == "user-message" => "SDK message entry point",
                "delivery" if catalog.contains_key(&format!("notification/{}", d.id)) => {
                    "Resolved by the notification transport"
                }
                "surface" | "trigger" if d.id == crate::host::LOCAL => "SDK local chat",
                "route" | "workflow" | "step" => "SDK local chat workflow",
                _ => return Err(Error(format!("missing project source for {key}"))),
            };
            index.system.insert(key.clone(), reason.into());
        }
        index.digests.insert(INDEX.into(), digest(&encode(&index)?));
        host.application().validate_project_sources(&index)?;
        Ok(index)
    }

    pub fn inspect_sources(&self, sources: &ProjectSources) -> Result<SourceManifest> {
        self.inspection_host()?
            .application()
            .validate_project_sources(sources)
    }

    /// Compare the embedded build inputs with the declaration, including omitted
    /// or extra files. No checkout is required on the deployment host.
    pub fn compiled_sources(&self, hashes: &BTreeMap<String, String>) -> Result<ProjectSources> {
        let index = self.source_index()?;
        for file in index.digests.keys().chain(hashes.keys()) {
            if index.digests.get(file) != hashes.get(file) {
                return Err(Error(format!(
                    "stale or unmapped source: {file}. Regenerate the Studio index from the trusted project."
                )));
            }
        }
        Ok(index)
    }

    fn checkout(&self, root: &Path) -> Result<ProjectSources> {
        super::validate(root).map_err(|e| Error(e.to_string()))?;
        let index = self.source_index()?;
        for (path, expected) in &index.digests {
            if path != INDEX && digest(&read_regular(root, path)?) != *expected {
                return Err(Error(format!("compiled source is stale: {path}")));
            }
        }
        Ok(index)
    }

    /// Explicit trusted build command. Writes only the deterministic compatibility file.
    pub fn generate_sources(&self, root: &Path) -> Result<()> {
        let root = root.canonicalize().map_err(|e| Error(e.to_string()))?;
        let bytes = encode(&self.checkout(&root)?)?;
        let output = root.join(INDEX);
        match output.symlink_metadata() {
            Ok(_) => {
                if read_regular(&root, INDEX)? == bytes {
                    return Ok(());
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(Error(error.to_string())),
        }
        let temp = root.join(format!(".{INDEX}.{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&temp).map_err(|e| Error(e.to_string()))?;
        let result = file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .and_then(|_| fs::rename(&temp, &output));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(|e| Error(e.to_string()))
    }

    /// Accept only the exact generated bytes. Legacy maps can still be read by Studio
    /// but cannot install registrations or substitute for trusted build evidence.
    pub fn check_sources(&self, root: &Path) -> Result<ProjectSources> {
        let root = root.canonicalize().map_err(|e| Error(e.to_string()))?;
        let index = self.checkout(&root)?;
        if read_regular(&root, INDEX)? != encode(&index)? {
            return Err(Error(format!(
                "stale or modified {INDEX}, regenerate from the project declaration"
            )));
        }
        Ok(index)
    }

    /// Link the verified build to the normal application and Studio catalog.
    pub fn verified_config<S: RunStore + StateStore + 'static>(
        &self,
        root: &Path,
        store: Arc<S>,
    ) -> Result<ApplicationConfig<'static, Arc<S>>> {
        let index = self.check_sources(root)?;
        let mut config = self.config(store)?;
        config.runtime.project_sources = Some(index);
        Ok(config)
    }
}

fn read_regular(root: &Path, relative: &str) -> Result<Vec<u8>> {
    let path = root.join(relative);
    let invalid = || Error(format!("missing or unsafe project file: {relative}"));
    let metadata = path.symlink_metadata().map_err(|_| invalid())?;
    if !metadata.is_file() || path.canonicalize().map_err(|_| invalid())? != path {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() != 1 {
            return Err(invalid());
        }
    }
    fs::read(path).map_err(|_| invalid())
}
