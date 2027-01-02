//! Studio discovery is a projection of the validated runtime registry.
mod build;
mod identity;
mod inspection;
pub use identity::LocalSource;
mod selection;
use crate::{Application, ChatSurface, Trigger, VerifiedCaller};
use agent360_core::{
    ComponentCall, Error, Invocation, Result, RunStore, catalog::*, telemetry::TraceContext,
};
pub use selection::GitReleases;
use serde_json::{Value, json};

/// Tool contracts may contain implementation annotations, sample credentials or defaults.
/// Expose structural constraints only, including for nested and generated schemas.
pub fn public_contract(schema: Value) -> Value {
    match schema {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter_map(|(key, value)| {
                    let safe = match key.as_str() {
                        "properties" | "$defs" | "definitions" => Value::Object(
                            value
                                .as_object()?
                                .iter()
                                .map(|(name, child)| (name.clone(), public_contract(child.clone())))
                                .collect(),
                        ),
                        "items"
                        | "additionalProperties"
                        | "allOf"
                        | "anyOf"
                        | "oneOf"
                        | "prefixItems" => public_contract(value),
                        "$ref" if value.as_str()?.starts_with("#/") => value,
                        "type" | "required" | "minimum" | "maximum" | "minLength" | "maxLength"
                        | "minItems" | "maxItems" | "uniqueItems" => value,
                        _ => return None,
                    };
                    Some((key, safe))
                })
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.into_iter().map(public_contract).collect()),
        Value::Bool(_) => schema,
        _ => Value::Null,
    }
}

fn component(kind: &str, id: &str, config: Value, references: Vec<String>) -> Descriptor {
    Descriptor {
        kind: kind.into(),
        id: id.into(),
        config,
        references,
        schema: json!({"type":"object","readOnly":true}),
    }
}
fn editable(mut d: Descriptor, properties: Value) -> Descriptor {
    d.schema = json!({"type":"object","additionalProperties":false,"properties":properties});
    d
}
pub fn target(call: ComponentCall) -> String {
    match call {
        ComponentCall::Agent { key } | ComponentCall::Delegate { target: key, .. } => {
            format!("agent/{key}")
        }
        ComponentCall::Tool { key }
            if key.starts_with("function/") || key.starts_with("step-definition/") =>
        {
            key
        }
        ComponentCall::Tool { key } => format!("tool/{key}"),
        ComponentCall::Workflow { key } | ComponentCall::FanOut { workflow: key, .. } => {
            format!("workflow/{key}")
        }
        ComponentCall::Model { provider, .. } => format!("provider/{provider}"),
        ComponentCall::ConnectedApp { app, .. } => format!("connected-app/{app}"),
        ComponentCall::Mcp { server, .. } => format!("mcp/{server}"),
        ComponentCall::Remember { agent } => format!("memory/{agent}"),
        ComponentCall::Delivery { sink } => format!("delivery/{sink}"),
        ComponentCall::NotificationBatch { sink } => format!("notification/{sink}"),
    }
}
fn invalid() -> Error {
    Error("configuration violates developer schema".into())
}
fn missing() -> Error {
    Error("catalog resource not found".into())
}
impl<S: RunStore> Application<'_, S> {
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }
    pub fn application_name(&self) -> &str {
        self.display_application
            .as_deref()
            .unwrap_or(&self.settings.application)
    }
    fn scope(&self) -> Result<String> {
        self.workspace.scope(self.application_name())
    }
    fn catalog(&self) -> Option<&dyn CatalogStore> {
        self.runtime.store().state_store()?.catalog()
    }
    fn persistent_catalog(&self) -> Result<&dyn CatalogStore> {
        self.catalog()
            .ok_or_else(|| Error("read-only catalog".into()))
    }
    pub fn supports_history(&self) -> bool {
        self.catalog().is_some()
    }
    pub fn supports_publication(&self) -> bool {
        !self.git_linked() && self.catalog().is_some()
    }
    pub fn source_default(&self, key: &str) -> Option<&Value> {
        self.settings.source_defaults.get(key)
    }
    pub fn source_configuration(&self, key: &str) -> Option<Value> {
        let mut d = self.definitions().remove(key)?;
        self.normalize_agent_settings(&mut d);
        Some(d.config)
    }
    pub fn definitions(&self) -> Manifest {
        let mut definitions = self.registered_definitions();
        for (key, config) in &self.settings.source_defaults {
            if let Some(d) = definitions.get_mut(key) {
                d.config = config.clone();
            }
        }
        definitions
    }
    fn registered_definitions(&self) -> Manifest {
        let mut manifest = Manifest::new();
        let mut add = |d: Descriptor| {
            manifest.insert(d.key(), d);
        };
        add(component(
            "application",
            self.application_name(),
            json!({"run_timeout_ms":self.settings.run_timeout_ms}),
            vec![],
        ));
        for (key, c) in &self.components {
            let Some(agent) = &c.agent else {
                add(component("executor", key, json!({}), vec![]));
                continue;
            };
            let mut refs = vec![
                format!("prompt/{key}"),
                format!("model/{key}"),
                format!("memory/{key}"),
            ];
            refs.extend(
                agent
                    .policy
                    .allowed_subagents
                    .iter()
                    .filter(|id| self.policy(id).is_some())
                    .map(|id| format!("agent/{id}")),
            );
            match &agent.policy.strategy {
                crate::AgentStrategy::Workflow { key } => refs.push(format!("workflow/{key}")),
                crate::AgentStrategy::Router { provider, .. } => {
                    refs.push(format!("provider/{provider}"))
                }
                _ => {}
            }
            add(editable(
                component("prompt", key, json!({"text":agent.instructions}), vec![]),
                json!({"text":{"type":"string","minLength":1,"maxLength":32768}}),
            ));
            let mut d = component("model", key, json!({"model":agent.model}), vec![]);
            if let Some((set, _)) = self.profile_set(key) {
                d.config["model"] = json!(set.initial);
                d.schema = self.model_schema(key);
            }
            add(d);
            add(component(
                "memory",
                key,
                json!({"short_term_messages":agent.policy.short_term_messages,"long_term":agent.policy.long_term.as_ref().map(|m|json!({"max_entries":m.max_entries,"retention_seconds":m.retention_seconds,"retrieve_limit":m.retrieve_limit,"write_after_reply":m.write_after_reply}))}),
                vec![],
            ));
            // A reservation has no binding or inbound routing until published.
            for surface in &agent.policy.optional_surfaces {
                let id = json!([key, surface]).to_string();
                add(component(
                    "surface-option",
                    &id,
                    json!({"destination":null}),
                    vec![format!("agent/{key}"), format!("surface/{surface}")],
                ));
            }
            for surface in &agent.policy.surfaces {
                let id = json!([key, surface]).to_string();
                refs.push(format!("binding/{id}"));
                add(editable(
                    component(
                        "binding",
                        &id,
                        json!({"enabled":true}),
                        vec![format!("surface/{surface}")],
                    ),
                    json!({"enabled":{"type":"boolean"}}),
                ));
            }
            for tool in c.executor.tool_definitions() {
                let id = json!([key, tool.name]).to_string();
                refs.push(format!("agent-tool/{id}"));
                add(editable(
                    component(
                        "agent-tool",
                        &id,
                        json!({"enabled":true}),
                        vec![format!("tool/{}", tool.name)],
                    ),
                    json!({"enabled":{"type":"boolean"}}),
                ));
                add(component(
                    "tool",
                    &tool.name,
                    json!({"input":public_contract(tool.input_schema)}),
                    vec![],
                ));
            }
            let calls = self
                .settings
                .declared_call_limits
                .get(key)
                .copied()
                .unwrap_or(agent.max_model_calls);
            add(editable(
                component(
                    "agent",
                    key,
                    json!({"name":agent.name,"max_model_calls":calls}),
                    refs,
                ),
                json!({"max_model_calls":{"type":"integer","minimum":1,"maximum":calls}}),
            ));
        }
        for (key, t) in &self.tools {
            add(component(
                "tool",
                key,
                json!({"input":public_contract(t.definition().input_schema),"output":t.output_schema().map(public_contract)}),
                vec![],
            ));
        }
        for (key, g) in &self.workflows {
            let mut steps = vec![];
            for node in g.nodes.values() {
                let id = json!([key, node.id]).to_string();
                steps.push(format!("step/{id}"));
                if crate::control(node).is_none() {
                    add(editable(
                        component(
                            "step-schema",
                            &crate::step_schema::identity(key, node),
                            json!({"input_schema":null,"output_schema":null}),
                            vec![],
                        ),
                        json!({"input_schema":{"type":"json-schema"},"output_schema":{"type":"json-schema"}}),
                    ));
                }
                let next = match &node.next {
                    crate::Transition::ForEach(plan) => vec![plan.body.clone(), plan.join.clone()],
                    crate::Transition::End => vec![],
                    crate::Transition::Next(id) => vec![id.clone()],
                    crate::Transition::Route { allowed, .. } => allowed.clone(),
                    crate::Transition::Parallel { branches, join } => branches
                        .values()
                        .chain(std::iter::once(join))
                        .cloned()
                        .collect(),
                };
                let mut step = component(
                    "step",
                    &id,
                    json!({"version":node.version,"approval":node.reviewer.is_some(),"effect":node.effect,"next":next,"output":node.output.name}),
                    node.task
                        .references()
                        .into_iter()
                        .map(target)
                        .filter(|k| {
                            !self.settings.selected.bodies.contains_key(k)
                                && !k.strip_prefix("mcp/").is_some_and(|id| {
                                    self.settings.selected.servers.contains_key(id)
                                })
                        })
                        .collect(),
                );
                if let Some(control) = crate::control(node) {
                    step.config["control"] = json!(control);
                    step.config["bounds"] = json!(control);
                    if matches!(control, crate::controls::Control::Collect { .. }) {
                        step.config["keys"] =
                            json!(crate::controls::collect_keys(g, &node.id).unwrap_or_default());
                    }
                    step = editable(step, json!({"control":{"type":"control"}}));
                }
                let limits = node.task.parameter_limits();
                if !limits.is_empty() {
                    let mut properties = json!({});
                    for (name, maximum) in limits {
                        let field = format!("parameter_{name}");
                        step.config[&field] = json!(maximum);
                        properties[field] = json!({"type":"integer","minimum":1,"maximum":maximum});
                    }
                    step = editable(step, properties);
                }
                add(step);
            }
            add(component(
                "workflow",
                key,
                json!({"start":g.start,"version":g.version,"max_steps":g.max_steps,"input":g.input.name,"output":g.output.name}),
                steps,
            ));
        }
        for (key, s) in &self.surfaces {
            let kind = match s {
                ChatSurface::Web => "web",
                ChatSurface::Slack => "slack",
            };
            add(component("surface", key, json!({"kind":kind}), vec![]));
        }
        for (key, t) in &self.triggers {
            let config = match t {
                Trigger::Cron { expression } => json!({"kind":"cron","expression":expression}),
                Trigger::UserMessage => json!({"kind":"message"}),
                Trigger::Webhook => json!({"kind":"webhook"}),
            };
            if let Some(task) = self
                .triggered_workflows
                .get(&(key.clone(), None))
                .and_then(|route| self.sdk_plans.get(&route.workflow))
                .and_then(|graph| graph.nodes.get(&graph.start))
                .and_then(crate::messaging::builtin)
            {
                let mut config = config;
                config["builtin"] = json!(task.kind.id());
                config["limit"] = json!(task.max);
                add(component(
                    "trigger",
                    key,
                    config,
                    vec![format!("notification/{}", task.sink)],
                ));
            } else {
                add(component("trigger", key, config, vec![]));
            }
        }
        for ((trigger, agent), route) in &self.triggered_workflows {
            if self.sdk_plans.contains_key(&route.workflow) {
                continue;
            }
            let mut refs = vec![
                format!("trigger/{trigger}"),
                format!("workflow/{}", route.workflow),
            ];
            if let Some(a) = agent {
                refs.push(format!("agent/{a}"))
            }
            add(component(
                "route",
                &json!([trigger, agent]).to_string(),
                json!({}),
                refs,
            ));
        }
        for (key, route) in &self.notification_routes {
            add(component(
                "notification",
                key,
                json!({}),
                vec![
                    format!("agent/{}", route.agent),
                    format!("surface/{}", route.surface),
                ],
            ));
        }
        for k in self.providers.keys() {
            add(component("provider", k, json!({}), vec![]))
        }
        for k in self.mcp.keys() {
            add(component("mcp", k, json!({}), vec![]))
        }
        for k in self.delivery_sinks.keys() {
            let refs = if self.notification_routes.contains_key(k) {
                vec![format!("notification/{k}")]
            } else {
                vec![]
            };
            add(component("delivery", k, json!({}), refs))
        }
        manifest
    }

    pub(crate) fn reconcile_catalog(&self) -> Result<()> {
        self.source_manifest()?;
        for graph in self.workflows.values() {
            for node in graph.nodes.values() {
                if node
                    .task
                    .parameter_limits()
                    .iter()
                    .any(|(name, max)| name.trim().is_empty() || *max == 0)
                {
                    return Err(invalid());
                }
            }
        }
        if !self.settings.source_defaults.is_empty() {
            let defaults = self.with_bindings(Snapshot {
                generation: 0,
                release: self.settings.release.clone(),
                components: self.registered_definitions(),
            })?;
            for (key, config) in &self.settings.source_defaults {
                let d = defaults
                    .components
                    .get(key)
                    .ok_or_else(|| Error(format!("unknown source component {key}")))?;
                let valid = match d.kind.as_str() {
                    "model" => self
                        .studio_models(&d.id)
                        .iter()
                        .any(|m| config == &json!({"model":m})),
                    "surface-option" => {
                        let [_, surface]: [String; 2] =
                            serde_json::from_str(&d.id).map_err(|_| invalid())?;
                        config == &json!({"destination":null})
                            || config == &json!({"destination":surface})
                            || [true, false].iter().any(|enabled| {
                                config == &json!({"destination":surface,"enabled":enabled})
                            })
                    }
                    "agent" | "binding" | "agent-tool" | "step-schema" | "step" => {
                        self.validate_fields(key, d, config).is_ok()
                    }
                    _ => false,
                };
                if !valid {
                    return Err(Error(format!("invalid source configuration for {key}")));
                }
            }
        }
        if self
            .components
            .keys()
            .any(|k| self.profile_set(k).is_some())
        {
            self.validate_profiles(&self.definitions())?;
        }
        if self.settings.call_ceilings.values().any(|v| *v == 0) {
            return Err(invalid());
        }
        if let Some(view) = &self.settings.git_releases {
            return self.check_active(view);
        }
        if let Some(store) = self.catalog() {
            store.reconcile(&self.scope()?, &self.settings.release, &self.definitions())?;
        }
        Ok(())
    }
    /// The caller must authorize the agent, assignment and tool together.
    pub fn assignment_description(&self, id: &str) -> Option<String> {
        let [agent, name] = serde_json::from_str::<[String; 2]>(id).ok()?;
        self.components
            .get(&agent)?
            .executor
            .tool_definitions()
            .into_iter()
            .find(|tool| tool.name == name)
            .map(|tool| tool.description)
            .filter(|text| !text.trim().is_empty())
    }

    pub fn studio_models(&self, key: &str) -> Vec<String> {
        let Some(agent) = self.components.get(key).and_then(|c| c.agent.as_ref()) else {
            return vec![];
        };
        if let Some((profiles, limit)) = self.profile_set(key) {
            return profiles
                .entries
                .keys()
                .filter_map(|name| {
                    profiles
                        .candidate(name, limit, false)
                        .ok()
                        .map(|c| c.selection())
                })
                .collect();
        }
        let mut models = agent.policy.studio_models.clone();
        models.insert(agent.model.clone());
        models
            .into_iter()
            .filter(|id| !id.trim().is_empty())
            .collect()
    }
    pub fn snapshot(&self, generation: Option<i64>) -> Result<Snapshot> {
        self.with_bindings(self.raw_snapshot(generation)?)
    }
    fn raw_snapshot(&self, generation: Option<i64>) -> Result<Snapshot> {
        if let Some(view) = &self.settings.git_releases {
            return self.selected(view, generation);
        }
        if self.settings.linked_sources {
            let registered = self.definitions();
            let current = match self.catalog() {
                Some(store) => store.snapshot(&self.scope()?, None)?,
                None => None,
            };
            let verified = current
                .filter(|s| s.components == registered && s.release == self.settings.release);
            let local = verified.unwrap_or_else(|| Snapshot {
                generation: 0,
                release: self.settings.release.clone(),
                components: registered,
            });
            if generation.is_some_and(|g| g != local.generation) {
                return Err(git::drift());
            }
            return Ok(local);
        }
        match self.catalog() {
            Some(db) => db.snapshot(&self.scope()?, generation)?.ok_or_else(missing),
            None if generation.is_none_or(|g| g == 0) => Ok(Snapshot {
                generation: 0,
                release: self.settings.release.clone(),
                components: self.definitions(),
            }),
            _ => Err(missing()),
        }
    }
    pub(crate) fn normalize_agent_settings(&self, d: &mut Descriptor) {
        if d.kind != "agent" {
            return;
        }
        let Some(policy) = self.policy(&d.id) else {
            return;
        };
        let exposed = !policy.surfaces.is_empty() || !policy.optional_surfaces.is_empty();
        if d.config.get("internal").is_none() {
            d.config["internal"] = json!(!exposed);
        }
        if exposed {
            d.schema["properties"]["internal"] = json!({"type":"boolean"});
        }
        if matches!(policy.strategy, crate::AgentStrategy::DefaultLoop) {
            for field in ["input_schema", "output_schema"] {
                d.schema["properties"][field] = json!({"type":"json-schema"});
                if d.config.get(field).is_none() {
                    d.config[field] = Value::Null;
                }
            }
        }
    }
    fn with_bindings(&self, mut snap: Snapshot) -> Result<Snapshot> {
        // Enrich older persisted schemas without rewriting history or invalidating overrides.
        for agent in snap.components.values_mut().filter(|d| d.kind == "agent") {
            self.normalize_agent_settings(agent);
            agent.schema["properties"]["name"] =
                json!({"type":"string","minLength":1,"maxLength":128});
        }
        for model in snap.components.values_mut().filter(|d| d.kind == "model") {
            let choices = self.studio_models(&model.id);
            if model.schema.get("profiles").is_none()
                && (choices.len() > 1 || self.profile_set(&model.id).is_some())
            {
                model.schema = self.model_schema(&model.id);
            }
        }
        // Materialize published attachments from this exact generation. No
        // bindings are inferred from globally installed transport names.
        let added: Vec<_> = snap
            .components
            .values()
            .filter(|d| d.kind == "surface-option" && !d.config["destination"].is_null())
            .cloned()
            .collect();
        for option in added {
            let [agent, surface]: [String; 2] =
                serde_json::from_str(&option.id).map_err(|_| invalid())?;
            if option.config["destination"] != surface {
                return Err(invalid());
            }
            // The original attachment revision implicitly enabled the destination.
            let enabled = match option.config.get("enabled") {
                Some(value) => value.as_bool().ok_or_else(invalid)?,
                None => true,
            };
            let binding = component(
                "binding",
                &option.id,
                json!({"enabled":enabled}),
                vec![format!("surface/{surface}")],
            );
            let key = binding.key();
            snap.components
                .get_mut(&format!("agent/{agent}"))
                .ok_or_else(invalid)?
                .references
                .push(key.clone());
            if snap.components.insert(key, binding).is_some() {
                return Err(invalid());
            }
        }
        Ok(snap)
    }
    /// Optional publication evidence for authorized history. Git uses a separate generation space.
    pub fn studio_publications(
        &self,
        viewer: &VerifiedCaller,
        generations: &[i64],
    ) -> Result<std::collections::BTreeMap<i64, PublicationInfo>> {
        if self.git_linked() || generations.is_empty() {
            return Ok(Default::default());
        }
        self.persistent_catalog()?
            .publications(&self.scope()?, generations, viewer.id())
    }

    /// Only persisted, active states count as agent versions.
    pub fn agent_history(&self, agent: &str) -> Result<Vec<Snapshot>> {
        if let Some(view) = &self.settings.git_releases {
            return self.reviewed_history(view, agent);
        }
        let mut history = self
            .persistent_catalog()?
            .agent_history(&self.scope()?, agent)?;
        for snapshot in &mut history {
            if let Some(agent) = snapshot.components.get_mut(&format!("agent/{agent}")) {
                self.normalize_agent_settings(agent);
            }
        }
        Ok(history)
    }

    /// Restore configurations only. The current registry owns references and executable code.
    pub fn restore_agent(
        &self,
        actor: &VerifiedCaller,
        agent: &str,
        base: i64,
        source: i64,
        permits: impl Fn(&str) -> bool,
    ) -> Result<Snapshot> {
        self.check_writable()?;
        let store = self.persistent_catalog()?;
        let scope = self.scope()?;
        let now = store.snapshot(&scope, None)?.ok_or_else(missing)?;
        if base != now.generation || now.release != self.settings.release || source >= base {
            return Err(Error("catalog generation conflict".into()));
        }
        let old = store.snapshot(&scope, Some(source))?.ok_or_else(missing)?;
        let mut pending = now.clone();
        let owned = |key: &&String| owned_by_agent(key, agent);
        if !now.components.contains_key(&format!("agent/{agent}"))
            || !now
                .components
                .keys()
                .filter(owned)
                .eq(old.components.keys().filter(owned))
        {
            return Err(invalid());
        }
        for key in now.components.keys().filter(owned) {
            if !permits(key) {
                return Err(Error("Studio access denied".into()));
            }
            let current = &now.components[key];
            let previous = &old.components[key];
            if current.references != previous.references {
                return Err(invalid());
            }
            if current.config == previous.config {
                continue;
            }
            let mut normalized = previous.clone();
            self.normalize_agent_settings(&mut normalized);
            let config = &normalized.config;
            if current.kind == "surface-option" {
                let [owner, surface]: [String; 2] =
                    serde_json::from_str(&current.id).map_err(|_| invalid())?;
                if owner != agent
                    || !self
                        .policy(agent)
                        .is_some_and(|p| p.optional_surfaces.contains(&surface))
                    || !self.surfaces.contains_key(&surface)
                    || !(config == &json!({"destination":null})
                        || config == &json!({"destination":surface})
                        || config == &json!({"destination":surface,"enabled":true})
                        || config == &json!({"destination":surface,"enabled":false}))
                {
                    return Err(invalid());
                }
            } else {
                self.validate_edit(base, key, config)?;
            }
            pending.components.get_mut(key).ok_or_else(missing)?.config = config.clone();
        }
        self.validate_profiles(&pending.components)?;
        self.with_bindings(pending)?;
        self.with_bindings(store.restore_agent(&scope, base, agent, source, actor.id())?)
    }
    pub fn component_history(&self, key: &str) -> Result<Vec<Value>> {
        if let Some(view) = &self.settings.git_releases {
            let mut versions = vec![];
            for record in view.history.values().chain([&view.active]) {
                let index = self.read_build(&record.release)?;
                if let Some(d) = index.descriptor(key) {
                    let mut projected = d.clone();
                    projected.schema = d.schema["contract"].clone();
                    versions.push(
                        json!({"revision":record.generation,"origin":"git","descriptor":projected}),
                    );
                }
            }
            return Ok(versions);
        }
        self.persistent_catalog()?.history(&self.scope()?, key)
    }
    pub(crate) fn pin(&self, ctx: &mut Invocation) -> Result<()> {
        if ctx.config_generation.is_none()
            && (self.catalog().is_some() || !self.settings.source_defaults.is_empty())
        {
            let now = self.snapshot(None)?;
            if now.release != self.settings.release {
                return Err(Error("incompatible active release".into()));
            }
            ctx.config_generation = Some(now.generation);
        }
        Ok(())
    }
    pub(crate) fn effective_agent(&self, key: &str, ctx: &mut Invocation) -> Result<()> {
        self.pin(ctx)?;
        ctx.model_override = None;
        // A fixture with no catalog has no generation. Its child invocation must
        // keep the same provenance as the workflow that verified the input.
        if ctx.config_generation.is_some() || self.profile_set(key).is_some() {
            let snapshot = self.snapshot(ctx.config_generation)?;
            let Some(agent) = snapshot.components.get(&format!("agent/{key}")) else {
                return Ok(());
            };
            let prompt = snapshot
                .components
                .get(&format!("prompt/{key}"))
                .ok_or_else(missing)?;
            let mut disabled = Vec::new();
            for reference in &agent.references {
                if reference.starts_with("agent-tool/")
                    && let Some(d) = snapshot.components.get(reference)
                    && d.config["enabled"] == false
                    && let Some(name) = d.references.first().and_then(|r| r.strip_prefix("tool/"))
                {
                    disabled.push(name.to_owned());
                }
            }
            let model = snapshot
                .components
                .get(&format!("model/{key}"))
                .and_then(|d| d.config["model"].as_str())
                .ok_or_else(invalid)?;
            let choice = self.resolve_profile(key, model)?;
            if choice.is_some() {
                self.validate_agent_profile(&snapshot.components, key)?;
            }
            let ceiling = choice.as_ref().map_or(usize::MAX, |c| c.calls);
            ctx.model_override = Some(ModelOverride {
                model: choice
                    .as_ref()
                    .map_or_else(|| model.into(), |c| c.model.clone()),
                options: choice.map(|c| c.options),
                input_schema: agent.config["input_schema"].clone(),
                output_schema: agent.config["output_schema"].clone(),
                text: prompt.config["text"].as_str().ok_or_else(invalid)?.into(),
                calls: (agent.config["max_model_calls"]
                    .as_u64()
                    .ok_or_else(invalid)? as usize)
                    .min(ceiling)
                    .min(*self.settings.call_ceilings.get(key).unwrap_or(&usize::MAX)),
                disabled,
            });
        }
        Ok(())
    }
    pub(crate) fn check_binding(&self, key: &str, surface: &str) -> Result<()> {
        let optional = self
            .policy(key)
            .is_some_and(|p| p.optional_surfaces.contains(surface));
        if optional || self.catalog().is_some() || !self.settings.source_defaults.is_empty() {
            let snapshot = self.snapshot(None)?;
            if snapshot
                .components
                .get(&format!("agent/{key}"))
                .is_some_and(|d| d.config["internal"] == true)
            {
                return Err(Error("agent is internal".into()));
            }
            let binding = format!("binding/{}", json!([key, surface]));
            if !snapshot
                .components
                .get(&binding)
                .is_some_and(|d| d.config["enabled"] == true)
            {
                return Err(Error("channel disabled".into()));
            }
        }
        Ok(())
    }
    pub fn validate_edit(&self, base: i64, key: &str, config: &Value) -> Result<()> {
        let now = self.snapshot(None)?;
        if now.generation != base || now.release != self.settings.release {
            return Err(Error("catalog generation conflict".into()));
        }
        let d = now.components.get(key).ok_or_else(missing)?;

        let mut next = now.components.clone();
        next.get_mut(key).ok_or_else(missing)?.config = config.clone();
        self.validate_profiles(&next)?;
        if d.kind == "model" {
            let models = self.studio_models(&d.id);
            return if (models.len() > 1 || self.profile_set(&d.id).is_some())
                && models.iter().any(|m| config == &json!({"model":m}))
            {
                Ok(())
            } else {
                Err(invalid())
            };
        }
        if d.kind == "surface-option" {
            let [agent, surface]: [String; 2] =
                serde_json::from_str(&d.id).map_err(|_| invalid())?;
            if !self
                .policy(&agent)
                .is_some_and(|p| p.optional_surfaces.contains(&surface))
                || !self.surfaces.contains_key(&surface)
            {
                return Err(invalid());
            }
            if now.components[&format!("agent/{agent}")].config["internal"] == true {
                return Err(invalid());
            }
            let binding = now.components.get(&format!("binding/{}", d.id));
            let expected = match binding {
                None if d.config["destination"].is_null() => json!({"destination":surface}),
                Some(b) if d.config["destination"] == surface => {
                    let enabled = b.config["enabled"].as_bool().ok_or_else(invalid)?;
                    json!({"destination":surface,"enabled":!enabled})
                }
                _ => return Err(invalid()),
            };
            return if *config == expected {
                Ok(())
            } else {
                Err(invalid())
            };
        }
        self.validate_fields(key, d, config)
    }
    fn validate_fields(&self, key: &str, d: &Descriptor, config: &Value) -> Result<()> {
        if d.kind == "step-schema" {
            self.validate_schema_edit(key, config)?;
        }
        let fields = config.as_object().ok_or_else(invalid)?;
        if fields
            .keys()
            .ne(d.config.as_object().ok_or_else(invalid)?.keys())
        {
            return Err(invalid());
        }
        for (k, v) in fields {
            if d.config[k] == *v {
                continue;
            }
            let rule = &d.schema["properties"][k];
            let valid = match rule["type"].as_str() {
                Some("control") => {
                    let [flow, id]: [String; 2] =
                        serde_json::from_str(&d.id).map_err(|_| invalid())?;
                    crate::controls::apply_control(
                        &mut self.workflow(&flow)?.clone(),
                        &id,
                        v.clone(),
                    )?;
                    true
                }
                Some("json-schema") => {
                    if !v.is_null() {
                        crate::agent_schema::compile(k, v)?;
                    }
                    true
                }
                Some("string") => v.as_str().is_some_and(|s| {
                    !s.trim().is_empty()
                        && s.len() as u64 <= rule["maxLength"].as_u64().unwrap_or(32768)
                }),
                Some("integer") => v
                    .as_u64()
                    .is_some_and(|n| n >= 1 && n <= rule["maximum"].as_u64().unwrap_or(0)),
                Some("boolean") => v.is_boolean(),
                _ => false,
            };
            if !valid {
                return Err(invalid());
            }
        }
        if d.schema["readOnly"] == true {
            return Err(invalid());
        }
        Ok(())
    }
    /// Simulate the prompt boundary without borrowing any live provider, tool or state.
    pub fn preview_edit(&self, draft: &Draft) -> Result<Value> {
        self.validate_edit(draft.base, &draft.key, &draft.config)?;
        let mut pending = self.raw_snapshot(Some(draft.base))?;
        let component = pending.components.get_mut(&draft.key).ok_or_else(missing)?;
        self.normalize_agent_settings(component);
        let before = std::mem::replace(&mut component.config, draft.config.clone());
        let mut diff =
            json!({"key":draft.key,"base":draft.base,"before":before,"after":draft.config});
        if component.kind == "model" && self.profile_set(&component.id).is_some() {
            diff["profiles"] = self.model_profiles(&component.id);
        }
        if component.kind == "prompt" {
            struct Offline;
            impl agent360_core::ModelProvider for Offline {
                fn complete(
                    &self,
                    r: &agent360_core::ModelRequest,
                ) -> agent360_core::ModelResult<agent360_core::ModelResponse> {
                    Ok(agent360_core::ModelResponse::text(
                        &r.model,
                        format!(
                            "{}\n{}",
                            r.messages[0].text_content(),
                            r.messages[1].text_content()
                        ),
                    ))
                }
            }
            let input = "Qualify Acme: 12 seats and USD 600 monthly budget.";
            let agent = crate::Agent::new(
                &component.id,
                draft.config["text"].as_str().ok_or_else(invalid)?,
                "offline",
            );
            diff["simulation"] = json!({"kind":"offline-request-echo","input":input,"output":crate::execute(&agent,&Offline,&[],input)?});
        }
        self.validate_profiles(&pending.components)?;
        self.with_bindings(pending)?;
        Ok(diff)
    }
    pub fn save_edit(
        &self,
        actor: &VerifiedCaller,
        base: i64,
        key: String,
        config: Value,
    ) -> Result<Draft> {
        self.check_writable()?;
        self.validate_edit(base, &key, &config)?;
        let d = Draft {
            id: TraceContext::fresh().trace_id,
            base,
            key,
            config,
            actor: actor.id().into(),
        };
        self.persistent_catalog()?.save_draft(&self.scope()?, &d)?;
        Ok(d)
    }
    pub fn get_edit(&self, id: &str) -> Result<Draft> {
        self.persistent_catalog()?.draft(&self.scope()?, id)
    }
    pub fn publish_edit(&self, actor: &VerifiedCaller, id: &str) -> Result<Snapshot> {
        self.publish_edits(actor, &[id.to_owned()], |_| true)
    }
    pub fn publish_edits(
        &self,
        actor: &VerifiedCaller,
        ids: &[String],
        allowed: impl Fn(&str) -> bool,
    ) -> Result<Snapshot> {
        self.check_writable()?;
        if ids.is_empty() || ids.len() > 64 {
            return Err(invalid());
        }
        let mut drafts = Vec::new();
        let mut pending = self.raw_snapshot(None)?;
        for id in ids {
            let d = self.get_edit(id)?;
            if !allowed(&d.key) {
                return Err(Error("Studio access denied".into()));
            }
            if d.base != pending.generation {
                return Err(Error("catalog generation conflict".into()));
            }
            self.validate_edit(d.base, &d.key, &d.config)?;
            pending
                .components
                .get_mut(&d.key)
                .ok_or_else(missing)?
                .config = d.config.clone();
            drafts.push(d);
        }
        for d in &drafts {
            if let Some(raw) = d.key.strip_prefix("surface-option/") {
                let [agent, _]: [String; 2] = serde_json::from_str(raw).map_err(|_| invalid())?;
                if pending.components[&format!("agent/{agent}")].config["internal"] == true {
                    return Err(invalid());
                }
            }
        }
        self.validate_profiles(&pending.components)?;
        self.with_bindings(pending)?;
        let snapshot =
            self.persistent_catalog()?
                .publish_many(&self.scope()?, &drafts, actor.id())?;
        self.with_bindings(snapshot)
    }
}

impl<S: RunStore> Application<'_, S> {
    /// Return authorized run metadata only. Never include invocation payloads.
    pub fn studio_runs(
        &self,
        caller: &VerifiedCaller,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Value>> {
        self.search_studio_runs(caller, offset, limit, |_| true)
    }
    pub fn search_studio_runs(
        &self,
        caller: &VerifiedCaller,
        offset: usize,
        limit: usize,
        filter: impl Fn(&Value) -> bool,
    ) -> Result<Vec<Value>> {
        self.studio_run_page(caller, offset, limit, None, filter)
            .map(|(rows, _)| rows)
    }

    /// Match trigger registrations across releases without exposing dispatch payloads.
    pub fn studio_run_page(
        &self,
        caller: &VerifiedCaller,
        offset: usize,
        limit: usize,
        route: Option<&str>,
        filter: impl Fn(&Value) -> bool,
    ) -> Result<(Vec<Value>, bool)> {
        let mut records = self.studio_run_index(caller, route)?;
        records.retain(filter);
        records.sort_by(|a, b| {
            b["created_ms"]
                .as_u64()
                .cmp(&a["created_ms"].as_u64())
                .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
        });
        let limit = limit.clamp(1, 200);
        let more = records.len() > offset.saturating_add(limit);
        Ok((records.into_iter().skip(offset).take(limit).collect(), more))
    }

    /// Authorized, content-free summaries. Callers can apply cross-page ordering
    /// without re-reading every execution for each intermediate page.
    pub fn studio_run_index(
        &self,
        caller: &VerifiedCaller,
        route: Option<&str>,
    ) -> Result<Vec<Value>> {
        let store = self.runtime.store().state_store().ok_or_else(missing)?;
        let binding = route
            .map(serde_json::from_str::<(String, Option<String>)>)
            .transpose()
            .map_err(|_| Error("invalid triggered workflow".into()))?;
        let mut registrations = std::collections::HashMap::new();
        let mut records = vec![];
        for (id, state) in store.list(&format!("execution:{}", self.settings.application))? {
            let Ok(run) = serde_json::from_value::<crate::GraphRun>(state.value) else {
                continue;
            };
            if let Some((trigger, target)) = &binding {
                // Children may inherit the parent's trigger identity.
                let Some(identity) = run.context.triggered_workflow_id.as_deref() else {
                    continue;
                };
                if run.context.parent_run.is_some() {
                    continue;
                }
                let registration = match registrations.entry(run.release.clone()) {
                    std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        let key = json!([self.settings.application, trigger, target, run.release]);
                        let saved = store.load("triggered_workflows", &key.to_string())?;
                        entry.insert(saved.map(|state| state.value).unwrap_or(Value::Null))
                    }
                };
                if registration["triggered_workflow_id"] != identity
                    || registration["definition"]["workflow"] != run.workflow
                {
                    continue;
                }
            }
            if self.inspect_run(&id, caller).is_err() {
                continue;
            }
            let key = agent360_core::telemetry::propagation_key(&self.settings.application, &id);
            let trace_id = store
                .load(agent360_core::telemetry::TRACE_SCOPE, &key)?
                .and_then(|state| serde_json::from_value::<TraceContext>(state.value).ok())
                .map(|ctx| ctx.trace_id);
            let mut row = run_summary(&run, false);
            let agents: std::collections::BTreeSet<_> = run
                .steps
                .values()
                .flat_map(|step| &step.attempt_history)
                .flat_map(|attempt| &attempt.agent_loops)
                .map(|record| &record.agent)
                .collect();
            if !agents.is_empty() {
                row["agents"] = json!(agents);
            }
            row["trace_id"] = json!(trace_id);
            records.push(row);
        }
        Ok(records)
    }
    pub fn configured_graph(&self, g: &crate::Graph, s: &Snapshot) -> Result<crate::Graph> {
        let mut graph = g.clone();
        for node in g.nodes.values().filter(|n| crate::control(n).is_some()) {
            let key = format!("step/{}", json!([g.id, node.id]));
            if let Some(config) = s.components.get(&key).and_then(|d| d.config.get("control")) {
                crate::controls::apply_control(&mut graph, &node.id, config.clone())?;
            }
        }
        Ok(graph)
    }
    pub(crate) fn execution_graph<'g>(
        &self,
        g: &'g crate::Graph,
        ctx: &Invocation,
    ) -> Result<std::borrow::Cow<'g, crate::Graph>> {
        if let Some(generation) = ctx.config_generation
            && g.nodes.values().any(|n| crate::control(n).is_some())
        {
            return self
                .configured_graph(g, &self.snapshot(Some(generation))?)
                .map(std::borrow::Cow::Owned);
        }
        Ok(std::borrow::Cow::Borrowed(g))
    }
    /// Resolve only retained messages belonging to this caller and this exact run.
    /// Operator access to the trace alone never confers conversation access.
    pub fn studio_exchange(&self, caller: &VerifiedCaller, id: &str) -> Result<Value> {
        let run = self.inspect_run(id, caller).map_err(|_| missing())?;
        if run.context.caller != caller.id() || run.id != id {
            return Err(missing());
        }
        let Some(cid) = run.context.conversation.as_deref() else {
            return Ok(json!({}));
        };
        let c = self.conversation(caller, cid).map_err(|_| missing())?;
        if c.caller != caller.id()
            || c.id != cid
            || c.application != self.settings.application
            || (c.user_id.is_some() && c.user_id != run.context.user_id)
        {
            return Err(missing());
        }
        let resolve = |question: bool| {
            let mut matches = c.messages.iter().filter(|m| {
                if m.run_id != id || m.parent_step.is_some() {
                    return false;
                }
                if question {
                    return m.id == format!("{id}/incoming")
                        && m.author == caller.id()
                        && (m.author_user.is_none() || m.author_user == c.user_id);
                }
                m.author != caller.id()
                    && m.author_user.is_none()
                    && (m.id == format!("{id}/result")
                        || (m.id.starts_with(&format!("{id}/{}/", m.author))
                            && m.id.ends_with("/reply")))
            });
            let m = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            let text = m
                .content
                .as_str()
                .or_else(|| m.content.get("text")?.as_str())?;
            Some(json!({"text":text,"ref":agent360_core::telemetry::message_ref(&m.id)}))
        };
        let question = resolve(true);
        let answer = (run.status == agent360_core::RunStatus::Succeeded)
            .then(|| resolve(false))
            .flatten();
        // A step may expose a reference to an already authorized message, never
        // an arbitrary input, prompt, provider response or workflow payload.
        let message_role = |value: &Value| {
            let text = value.as_str().or_else(|| value.get("text")?.as_str())?;
            match (
                question.as_ref().and_then(|q| q["text"].as_str()) == Some(text),
                answer.as_ref().and_then(|a| a["text"].as_str()) == Some(text),
            ) {
                (true, false) => Some("question"),
                (false, true) => Some("answer"),
                _ => None,
            }
        };
        let mut details = json!({});
        let mut legacy_attempts = Vec::new();
        for step in run.steps.values() {
            for attempt in &step.attempt_history {
                let input = message_role(&attempt.input);
                let output = attempt.output.as_ref().and_then(message_role);
                if let Some(span) = attempt.span_id.as_deref() {
                    details[span] = json!({"input_message":input,"output_message":output});
                } else if input.is_some() || output.is_some() {
                    // Older snapshots have no span ID. Use the same visit identity
                    // as execution_flow, without exposing paths or raw values.
                    legacy_attempts.push(json!({
                        "node":step.node, "order":step.order, "number":attempt.number,
                        "input_message":input, "output_message":output
                    }));
                }
                for agent_loop in &attempt.agent_loops {
                    let Some(agent_policy) = self.policy(&agent_loop.agent) else {
                        continue;
                    };
                    let policy = &agent_policy.tool_history;
                    let Some(project) = agent_policy
                        .execution
                        .inspect_tool_history
                        .filter(|_| policy.enabled)
                    else {
                        continue;
                    };
                    for tool in agent_loop.iterations.iter().flat_map(|t| &t.tools) {
                        let Some(span) = tool.span_id.as_deref() else {
                            continue;
                        };
                        let mut retained = c.history.iter().filter_map(|entry| match entry {
                            crate::ConversationHistory::Tool {
                                agent,
                                run_id,
                                step_id,
                                attempt: n,
                                exchange,
                                ..
                            } if agent == &agent_loop.agent
                                && run_id == id
                                && step_id == &attempt.step
                                && *n as usize == attempt.number
                                && exchange.span_id.as_deref() == Some(span)
                                && exchange.tool == tool.name =>
                            {
                                Some(exchange)
                            }
                            _ => None,
                        });
                        let Some(exchange) = retained.next() else {
                            continue;
                        };
                        if retained.next().is_some() {
                            continue;
                        }
                        let input = policy
                            .keep_arguments
                            .then(|| project(&tool.name, &exchange.arguments, false))
                            .flatten();
                        let output = exchange
                            .result
                            .as_ref()
                            .filter(|_| policy.keep_results)
                            .and_then(|v| project(&tool.name, v, true));
                        details[span] = json!({"tool":tool.name,"input":input,"output":output});
                    }
                }
            }
        }
        Ok(json!({
            "question":question, "answer":answer, "details":details,
            "legacy_attempts":legacy_attempts
        }))
    }
    pub fn studio_trace(
        &self,
        caller: &VerifiedCaller,
        id: &str,
    ) -> Result<(Option<TraceContext>, Value)> {
        let run = self.inspect_run(id, caller).map_err(|_| missing())?;
        let key = agent360_core::telemetry::propagation_key(&self.settings.application, id);
        let trace = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(missing)?
            .load(agent360_core::telemetry::TRACE_SCOPE, &key)?
            .and_then(|v| serde_json::from_value(v.value).ok());
        let mut detail = run_summary(&run, true);
        detail["flow"] = run.execution_flow();
        if run.context.service_revision.is_some() {
            detail["access"] = self
                .recorded_access(&run)
                .unwrap_or_else(|_| json!({"unavailable":true}));
        }
        detail["events"] = json!(run.events);
        detail["execution"] = self.release_detail(&run, caller);
        detail["controls"] = json!(control_summary(&run));
        detail["messaging"] = json!(
            self.workflow_at(&run.workflow, &run.release, run.context.explicit_reply)
                .ok()
                .and_then(|graph| messaging_summary(&run, graph, |step| self
                    .messaging_child_statuses(id, step, caller)
                    .ok()))
        );
        Ok((trace, detail))
    }
}

// Legacy records may have timed attempts but no run timestamp or retained spans.
fn run_summary(run: &crate::GraphRun, detail: bool) -> Value {
    use agent360_core::RunStatus;
    let attempts = run
        .steps
        .values()
        .flat_map(|s| s.attempt_history.iter().map(move |a| (&s.node, a)));
    let start = run
        .created_ms
        .or_else(|| attempts.clone().map(|(_, a)| a.started_unix_ms).min());
    let last = attempts
        .clone()
        .filter_map(|(_, a)| a.finished_unix_ms)
        .max();
    let duration = if matches!(
        run.status,
        RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled
    ) {
        run.started_ms
            .zip(run.ended_ms)
            .or_else(|| start.zip(last))
            .and_then(|(s, e)| e.checked_sub(s))
    } else {
        None
    };
    let source = match run.context.reply_surface.as_deref() {
        Some("slack") => Some("Slack"),
        Some("web") => Some("Web"),
        _ if run.context.parent_run.is_some() => Some("Workflow"),
        _ => None,
    };
    let mut result = json!({"id":run.id,"created_ms":start,"time_from_attempt":run.created_ms.is_none()&&start.is_some(),"duration_ms":duration,"source":source,"workflow":run.workflow,"status":run.status,"release":run.release,"generation":run.context.config_generation,"agent":run.context.addressed_agent,"parent":run.context.parent_run});
    // Never use a provider thread, user identity, or raw channel as a conversation ID.
    if let Some(id) = run
        .context
        .conversation
        .as_deref()
        .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        result["conversation_id"] = json!(id);
    }
    result["started_ms"] = json!(run.started_ms);
    result["ended_ms"] = json!(run.ended_ms);
    if run.status == RunStatus::Failed {
        let failed = attempts
            .clone()
            .filter(|(_, a)| a.error.is_some() || a.outcome == "failed")
            .max_by_key(|(_, a)| a.started_unix_ms);
        result["failed_step"] = json!(failed.map(|(node, _)| node));
        // Never serialize the stored error. Older provider errors have no finer classification.
        result["reason"] = json!(match run.error.as_deref() {
            Some("gemini provider: UnsupportedContent") => "gemini_unsupported_content",
            _ if run.stop_reason == Some(agent360_core::StopReason::DeadlineExceeded) =>
                "deadline_exceeded",
            _ => "operation_failed",
        });
    }
    if detail {
        let mut rows:Vec<_>=attempts.map(|(node,a)|json!({"node":node,"number":a.number,"start":a.started_unix_ms,"end":a.finished_unix_ms,"outcome":a.outcome})).collect();
        rows.sort_by_key(|r| r["start"].as_u64());
        result["attempts"] = json!(rows);
    }
    result
}

fn control_summary(run: &crate::GraphRun) -> Vec<Value> {
    use crate::Decision;
    let mut rows = Vec::new();
    for (path, step) in &run.steps {
        let mut row = json!({"node":step.node,"status":step.status});
        match &step.decision {
            Some(Decision::Chosen { target, label }) => {
                row["edge"] = json!(label);
                row["target"] = json!(target);
            }
            Some(Decision::ForEach(_)) => {
                row["total"] = json!(
                    step.output
                        .as_ref()
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len)
                );
                let prefix = format!("{path}/item:");
                row["completed"] = json!(
                    run.steps
                        .iter()
                        .filter(|(k, s)| k.starts_with(&prefix) && s.decision.is_some())
                        .count()
                );
            }
            Some(Decision::Parallel { branches, join }) => {
                row["join"] = json!(join);
                let reports: Vec<_> = branches
                    .iter()
                    .map(|(label, id)| {
                        let prefix = format!("{path}/{label}/");
                        let latest = run
                            .steps
                            .iter()
                            .filter(|(k, _)| k.starts_with(&prefix))
                            .map(|(_, s)| s)
                            .max_by_key(|s| s.order);
                        let status = latest.map(|s| {
                            if let Some(approval) = &s.approval {
                                match approval.decision {
                                    None => return "Pending approval",
                                    Some(false) => return "Denied",
                                    _ => {}
                                }
                            }
                            if s.status == "running"
                                && s.attempt_history
                                    .last()
                                    .is_some_and(|a| a.outcome == "failed")
                            {
                                return "Retry pending";
                            }
                            s.status.as_str()
                        });
                        json!({"id":id,"status":status,"attempts":latest.map_or(0,|s|s.attempts)})
                    })
                    .collect();
                row["branches"] = Value::Array(reports);
            }
            _ => continue,
        }
        rows.push(row)
    }
    rows
}
fn messaging_summary(
    run: &crate::GraphRun,
    graph: &crate::Graph,
    statuses: impl FnOnce(&str) -> Option<Vec<agent360_core::RunStatus>>,
) -> Option<Value> {
    use crate::messaging::{Kind, Reply, builtin};
    let (key, step, task) = run
        .steps
        .iter()
        .filter_map(|(id, s)| Some((id, s, builtin(graph.nodes.get(&s.node)?)?)))
        .max_by_key(|(_, s, _)| s.order)?;
    let requested_format = |value: &Value| {
        if value.is_string() {
            "text"
        } else {
            "A2UI 1.0"
        }
    };
    if task.kind.reply() {
        let reply = step
            .output
            .clone()
            .and_then(|v| serde_json::from_value::<Reply>(v).ok());
        let mode = reply
            .as_ref()
            .map(|r| r.effective.as_str())
            .unwrap_or(match run.status {
                agent360_core::RunStatus::Failed | agent360_core::RunStatus::Cancelled => {
                    "interrupted"
                }
                _ => "pending",
            });
        return Some(json!({
        "audience":if run.context.shared_reply{"Shared thread"}else{"Private origin"},
        "input":if task.producer.is_some(){"producer"}else{requested_format(&step.input)},
        "format":"A2UI 1.0 + plain text","requested":task.mode,"effective":mode,
        "reason":reply.and_then(|r|r.reason)
        }));
    }
    let group = task.kind == Kind::NotifyGroup;
    let children = if group { statuses(key) } else { None };
    let input = if group {
        let items = step
            .input
            .as_array()
            .or_else(|| step.input["items"].as_array())?;
        if items
            .iter()
            .all(|n| n["content"].is_string() || n["input"]["content"]["text"].is_string())
        {
            "text"
        } else if items
            .iter()
            .all(|n| n["content"].is_object() || n["input"]["content"]["ui"].is_object())
        {
            "A2UI 1.0"
        } else {
            "mixed"
        }
    } else {
        if task.delivery_input && step.input["content"]["text"].is_string() {
            "text"
        } else {
            requested_format(&step.input["content"])
        }
    };
    Some(
        json!({"audience":if group{"Separate recipients"}else{"One recipient"},"children":children,
 "input":input,"format":"A2UI 1.0 + plain text","requested":"final_only","effective":"final"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tool_contracts_exclude_samples_and_implementation_metadata() {
        let public = public_contract(
            json!({"type":"object","properties":{"default":{"type":"string","default":"secret","examples":["secret"],"description":"secret"},"rows":{"items":{"$ref":"https://secret","x-api-key":"secret"}}},"$defs":{"input":{"const":"secret"}}}),
        );
        assert_eq!(public["properties"]["default"]["type"], "string");
        assert!(!public.to_string().contains("secret"));
    }
}
