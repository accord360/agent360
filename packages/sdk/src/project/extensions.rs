//! Project-owned definitions and adapters. No registration path opens a connection.
use super::registry::{ProjectBuilder, ProjectResource, ProjectSource};
use crate::{
    Error, Function, JsonSchema, Result, Tool, function_authoring::component_metadata,
    isolation::Skill,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

type Names = BTreeSet<String>;
fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id.split('.').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}
fn names<'a>(v: impl IntoIterator<Item = &'a str>) -> Names {
    v.into_iter().map(str::to_owned).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AppOperation {
    pub name: String,
    pub input: Value,
    pub output: Value,
    pub scopes: Names,
}
impl AppOperation {
    pub fn typed<I: JsonSchema, O: JsonSchema>(name: &str, scopes: &[&str]) -> Self {
        let meta = component_metadata::<I, O>(name, "");
        Self {
            name: name.into(),
            input: meta.input_schema,
            output: meta.output_schema,
            scopes: names(scopes.iter().copied()),
        }
    }
}
/// Implementations declare their actual supported contracts. Calls go through the host.
pub trait AppAdapter: Send + Sync {
    fn id(&self) -> &str;
    fn operations(&self) -> Vec<AppOperation>;
    fn execute(
        &self,
        operation: &str,
        input: Value,
        resource: &str,
        credential: &str,
    ) -> Result<Value>;
}
pub struct ConnectedApp {
    pub(crate) id: String,
    pub(crate) adapter_id: String,
    pub(crate) adapter: Option<Arc<dyn AppAdapter>>,
    pub(crate) operations: Vec<AppOperation>,
}
impl ConnectedApp {
    pub fn builder(id: &str) -> Self {
        Self {
            id: id.into(),
            adapter_id: String::new(),
            adapter: None,
            operations: vec![],
        }
    }
    pub fn adapter(mut self, a: impl AppAdapter + 'static) -> Self {
        self.adapter_id = a.id().into();
        self.adapter = Some(Arc::new(a));
        self
    }
    pub fn adapter_ref(mut self, id: &str) -> Self {
        self.adapter_id = id.into();
        self.adapter = None;
        self
    }
    pub fn operation<I: JsonSchema, O: JsonSchema>(
        mut self,
        name: &str,
        scopes: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Self {
        let mut op = AppOperation::typed::<I, O>(name, &[]);
        op.scopes = scopes.into_iter().map(|s| s.as_ref().into()).collect();
        self.operations.push(op);
        self
    }
    pub fn reference(&self) -> &str {
        &self.id
    }
    pub fn build(self) -> Result<Self> {
        validate_operations(&self.id, &self.operations)?;
        if !valid(&self.adapter_id) || self.operations.iter().any(|o| o.scopes.is_empty()) {
            return Err(Error("invalid adapter or empty app scope".into()));
        }
        Ok(self)
    }
}
fn validate_operations(id: &str, ops: &[AppOperation]) -> Result<()> {
    let mut seen = BTreeSet::new();
    if !valid(id)
        || ops.is_empty()
        || ops.iter().any(|op| {
            !valid(&op.name)
                || !seen.insert(&op.name)
                || op
                    .scopes
                    .iter()
                    .any(|s| s.trim().is_empty() || s.len() > 256)
        })
    {
        return Err(Error(format!("invalid or duplicate operations in {id}")));
    }
    Ok(())
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppRequirement {
    pub tool: Option<String>,
    pub app: String,
    pub scopes: Names,
}
pub struct McpServer {
    public: Option<Arc<dyn agent360_core::McpServer>>,
    pub(crate) id: String,
    pub(crate) endpoint: String,
    pub(crate) tools: Vec<AppOperation>,
    pub(crate) needs: Vec<AppRequirement>,
}
impl McpServer {
    pub fn builder(id: &str) -> Self {
        Self {
            public: None,
            id: id.into(),
            endpoint: String::new(),
            tools: vec![],
            needs: vec![],
        }
    }
    /// Opt in an unauthenticated transport with no delegated application needs.
    pub fn public_transport(mut self, transport: impl agent360_core::McpServer + 'static) -> Self {
        self.public = Some(Arc::new(transport));
        self
    }
    pub fn endpoint_ref(mut self, id: &str) -> Self {
        self.endpoint = id.into();
        self
    }
    pub fn tool<I: JsonSchema, O: JsonSchema>(mut self, id: &str) -> Self {
        self.tools.push(AppOperation::typed::<I, O>(id, &[]));
        self
    }
    pub fn requires_app<const N: usize>(
        mut self,
        tool: &str,
        app: &str,
        scopes: [&str; N],
    ) -> Self {
        self.needs.push(AppRequirement {
            tool: Some(tool.into()),
            app: app.into(),
            scopes: names(scopes),
        });
        self
    }
    pub fn server_app<const N: usize>(mut self, app: &str, scopes: [&str; N]) -> Self {
        self.needs.push(AppRequirement {
            tool: None,
            app: app.into(),
            scopes: names(scopes),
        });
        self
    }
    pub fn build(self) -> Result<Self> {
        validate_operations(&self.id, &self.tools)?;
        let mut unique = BTreeSet::new();
        if (self.public.is_some() && !self.needs.is_empty())
            || !valid(&self.endpoint)
            || self.needs.iter().any(|n| {
                n.scopes.is_empty()
                    || !valid(&n.app)
                    || !unique.insert((&n.tool, &n.app))
                    || n.tool
                        .as_ref()
                        .is_some_and(|t| !self.tools.iter().any(|o| o.name == *t))
            })
        {
            return Err(Error(format!(
                "invalid endpoint or dependency for {}",
                self.id
            )));
        }
        Ok(self)
    }
}
#[derive(Default)]
pub(crate) struct Extensions {
    pub access: Vec<crate::services::Access>,
    pub policies: BTreeMap<(String, Option<String>), crate::services::Policy>,
    pub presets: BTreeMap<String, TriggerPreset>,
    pub routes: Vec<(TriggerPreset, String, String)>,
    pub steps: BTreeMap<String, Arc<dyn Tool>>,
    pub text_steps: BTreeSet<String>,
    pub owners: BTreeMap<String, String>,
    pub functions: BTreeMap<String, Arc<dyn Tool>>,
    pub skills: BTreeMap<String, Skill>,
    pub apps: BTreeMap<String, ConnectedApp>,
    pub adapters: BTreeMap<String, Arc<dyn AppAdapter>>,
    pub servers: BTreeMap<String, Arc<McpServer>>,
    pub errors: Vec<String>,
}
impl Extensions {
    pub fn validate(&self) -> Result<()> {
        if let Some(e) = self.errors.first() {
            return Err(Error(e.clone()));
        }
        for (id, app) in &self.apps {
            let adapter = self
                .adapters
                .get(&app.adapter_id)
                .ok_or_else(|| Error(format!("missing adapter for {id}")))?;
            let supported = adapter.operations();
            validate_operations(adapter.id(), &supported)?;
            if app.operations.iter().any(|op| !supported.contains(op)) {
                return Err(Error(format!("unsupported operation or scopes for {id}")));
            }
        }
        for (server, s) in &self.servers {
            for need in &s.needs {
                let app = self
                    .apps
                    .get(&need.app)
                    .ok_or_else(|| Error(format!("missing app {} for {server}", need.app)))?;
                if !app
                    .operations
                    .iter()
                    .any(|op| need.scopes.is_subset(&op.scopes))
                {
                    return Err(Error(format!("unsupported scopes for {server}")));
                }
            }
        }
        Ok(())
    }
}
fn resource(kind: &str, id: &str, src: ProjectSource) -> ProjectResource {
    ProjectResource::new(kind, id, src, json!({"type":"object"})).writer(crate::SourceWriter::Rust)
}
impl ProjectBuilder {
    pub fn function<
        I: DeserializeOwned + JsonSchema + 'static,
        O: Serialize + JsonSchema + 'static,
    >(
        mut self,
        f: Function<I, O>,
        src: ProjectSource,
    ) -> Self {
        let (id, handler) = f.as_tool(&f.name);
        self.extensions.functions.insert(id.clone(), handler);
        self.resource(resource("function", &id, src))
    }
    pub fn bound_function<
        I: JsonSchema + Serialize + DeserializeOwned + 'static,
        O: JsonSchema + Serialize + DeserializeOwned + 'static,
    >(
        mut self,
        id: &str,
        call: crate::Callable<I, O>,
        src: ProjectSource,
    ) -> Self {
        let (_, t) = call.as_tool(id, id);
        self.extensions.functions.insert(id.to_owned(), t);
        self.resource(resource("function", id, src))
    }
    pub fn skill(mut self, id: &str, skill: Skill, src: ProjectSource) -> Self {
        self.extensions.skills.insert(id.into(), skill);
        self.resource(resource("skill", id, src))
    }
    pub fn app_adapter(mut self, a: impl AppAdapter + 'static) -> Self {
        let id = a.id().to_owned();
        if self
            .extensions
            .adapters
            .insert(id.clone(), Arc::new(a))
            .is_some()
        {
            self.extensions
                .errors
                .push(format!("duplicate adapter: {id}"))
        }
        self
    }
    pub fn connected_app(mut self, mut app: ConnectedApp, src: ProjectSource) -> Self {
        let id = app.id.clone();
        if let Some(adapter) = app.adapter.take()
            && self
                .extensions
                .adapters
                .insert(app.adapter_id.clone(), adapter)
                .is_some()
        {
            self.extensions
                .errors
                .push(format!("duplicate adapter: {}", app.adapter_id))
        }
        self.extensions.apps.insert(id.clone(), app);
        self.resource(resource("connected-app", &id, src))
    }
    pub fn mcp_server(mut self, server: McpServer, src: ProjectSource) -> Self {
        let mut r = resource("mcp-server", &server.id, src);
        for a in &server.needs {
            r = r.requires("connected-app", &a.app)
        }
        for op in &server.tools {
            let id = format!("{}.{}", server.id, op.name);
            self = self.resource(resource("mcp-tool", &id, src).requires("mcp-server", &server.id))
        }
        self.extensions
            .servers
            .insert(server.id.clone(), Arc::new(server));
        self.resource(r)
    }
}
impl super::registry::Project {
    pub(super) fn authored(&self) -> Result<crate::inventory::Authored> {
        use super::registry::Definition;
        use crate::inventory::{Authored, PublicDefinition};
        use crate::{UseRole, git, public_contract};
        let mut all = Authored::default();
        for (key, d) in &self.declarations {
            let (kind, id) = key.split_once('/').expect("validated project registration");
            let mut view = PublicDefinition {
                source: Some(d.source.path.to_string()),
                version: git::digest(&(key, d.source.text))?,
                description: id.replace(['-', '_'], " "),
                ..Default::default()
            };
            let mut refs = vec![];
            let mut contracts = vec![];
            match &d.value {
                Definition::Resource(r) => refs.extend(r.references.iter().cloned()),
                Definition::Agent(agent) => refs.extend(agent.resources.iter().cloned()),
                Definition::Tool(t) => {
                    if let Some(b) = t.binding() {
                        contracts.push((id, b))
                    }
                    for call in t.references() {
                        let to = match call {
                            crate::ComponentCall::Mcp { server, tool } => {
                                format!("mcp-tool/{server}.{tool}")
                            }
                            other => crate::component_target(other),
                        };
                        all.edges
                            .push((key.clone(), id.to_owned(), UseRole::Dependency, to));
                    }
                }
                Definition::Workflow(graph) => {
                    refs.extend(
                        self.workflow_resources
                            .get(key)
                            .into_iter()
                            .flatten()
                            .filter(|r| !r.starts_with("step-definition/"))
                            .cloned(),
                    );
                    for node in graph.nodes.values() {
                        if let Some(b) = node.task.binding() {
                            contracts.push((node.id.as_str(), b))
                        }
                        for call in node.task.references() {
                            let to = match call {
                                crate::ComponentCall::Mcp { server, tool } => {
                                    format!("mcp-tool/{server}.{tool}")
                                }
                                other => crate::component_target(other),
                            };
                            all.edges
                                .push((key.clone(), node.id.clone(), UseRole::Step, to));
                        }
                        if super::registry::call_agent::operation(node).is_some() {
                            all.edges.push((
                                key.clone(),
                                format!("{}:operation", node.id),
                                UseRole::Step,
                                "step-definition/generate-response".into(),
                            ));
                        }
                        if let Some(s) = agent360_application::messaging::builtin(node) {
                            all.edges.push((
                                key.clone(),
                                node.id.clone(),
                                UseRole::Step,
                                format!("step-definition/{}", s.kind.id()),
                            ));
                        }
                    }
                }
                Definition::Trigger(t, _) => refs.push(format!("workflow/{}", t.workflow)),
                _ => {}
            }
            for target in refs {
                let role = if target.starts_with("skill/") {
                    UseRole::Skill
                } else {
                    UseRole::Dependency
                };
                all.edges.push((key.clone(), target.clone(), role, target));
            }
            match kind {
                "function" => {
                    let f = self.function(id)?;
                    let meta = f.definition();
                    if let Some(b) = f.binding() {
                        contracts.push((id, b))
                    }
                    for call in f.references() {
                        all.edges.push((
                            key.clone(),
                            id.into(),
                            UseRole::Dependency,
                            crate::component_target(call),
                        ))
                    }
                    view.description = meta.description;
                    view.input = public_contract(meta.input_schema);
                    view.output = f.output_schema().map(public_contract).unwrap_or_default();
                }
                "skill" => {
                    if let Some(s) = self.extensions.skills.get(id) {
                        view.version = s.digest()?;
                        view.effects = s.capabilities.iter().cloned().collect()
                    }
                }
                "mcp-tool" => {
                    let (server, op) = self
                        .extensions
                        .servers
                        .iter()
                        .flat_map(|(s, d)| d.tools.iter().map(move |t| (s, t)))
                        .find(|(s, t)| format!("{s}.{}", t.name) == id)
                        .ok_or_else(|| Error("missing MCP definition".into()))?;
                    view.description = format!("{server} · {}", op.name);
                    view.input = public_contract(op.input.clone());
                    view.output = public_contract(op.output.clone());
                }
                "connected-app" => {
                    if let Some(app) = self.extensions.apps.get(id) {
                        view.effects = app.operations.iter().map(|o| o.name.clone()).collect()
                    }
                }
                "trigger-preset" => {
                    let preset = self
                        .extensions
                        .presets
                        .get(id)
                        .ok_or_else(|| Error("missing preset".into()))?;
                    view.description = preset.label.into();
                }
                "step-definition"
                    if id == super::registry::call_agent::KEY
                        && matches!(&d.value, Definition::Step(_, true)) =>
                {
                    view.description = "Call Agent".into();
                    view.origin = Some("sdk".into());
                }
                "step-definition" if id.starts_with("sdk.") => {
                    view.description = match id {
                        crate::START_ID | crate::END_ID => {
                            id.trim_start_matches("sdk.").to_uppercase()
                        }
                        _ => id.trim_start_matches("sdk.").replace('-', " "),
                    };
                    view.origin = Some("sdk".into())
                }
                "agent" | "workflow" | "step-definition" | "tool" | "mcp-server" => {}
                _ => continue,
            }
            if !contracts.is_empty() {
                view.version = git::digest(&(&view.version, contracts))?
            }
            all.definitions.insert(key.clone(), view);
        }
        // A callable's contract belongs to its target, before any placement maps.
        for d in self.declarations.values() {
            let mut describe =
                |calls: Vec<crate::ComponentCall>,
                 binding: Option<&agent360_core::composition::BindingContract>| {
                    if let Some(c) = binding {
                        for call in calls {
                            if let crate::ComponentCall::Workflow { key } = call
                                && let Some(item) =
                                    all.definitions.get_mut(&format!("workflow/{key}"))
                            {
                                item.input = public_contract(c.input_schema.clone());
                                item.output = public_contract(c.output_schema.clone());
                            }
                        }
                    }
                };
            match &d.value {
                Definition::Tool(t) => describe(t.references(), t.binding()),
                Definition::Workflow(g) => {
                    for n in g.nodes.values() {
                        describe(n.task.references(), n.task.binding())
                    }
                }
                _ => {}
            }
        }
        for a in &self.extensions.access {
            if let Some((id, _)) = &a.skill {
                all.edges.push((
                    a.owner.clone(),
                    a.placement.clone(),
                    UseRole::Skill,
                    format!("skill/{id}"),
                ))
            }
        }
        let mut seen = BTreeSet::new();
        for (preset, agent, surface) in &self.extensions.routes {
            if self.extensions.presets.get(preset.id) != Some(preset)
                || !seen.insert((agent, surface))
            {
                return Err(Error(format!(
                    "missing or duplicate message preset {}",
                    preset.id
                )));
            }
            let Some(Definition::Agent(def)) = self
                .declarations
                .get(&format!("agent/{agent}"))
                .map(|v| &v.value)
            else {
                return Err(Error("missing route agent".into()));
            };
            let Some(Definition::Surface(s)) = self
                .declarations
                .get(&format!("surface/{surface}"))
                .map(|v| &v.value)
            else {
                return Err(Error("missing route surface".into()));
            };
            if !def.policy.surfaces.contains(surface)
                || !matches!(
                    (s, preset.surface),
                    (crate::ChatSurface::Web, ChatSurfaceKind::Web)
                        | (crate::ChatSurface::Slack, ChatSurfaceKind::Slack)
                )
            {
                return Err(Error("incompatible route surface".into()));
            }
            let workflow = def
                .route
                .as_ref()
                .ok_or_else(|| Error("missing message workflow".into()))?;
            all.edges.push((
                format!("workflow/{workflow}"),
                format!("route/{}", json!(["user-message", agent])),
                UseRole::Route,
                format!("trigger-preset/{}", preset.id),
            ));
        }
        Ok(all)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSurfaceKind {
    Web,
    Slack,
}

/// Reusable event contract. Contains no installation, endpoint secret or route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriggerPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub surface: crate::ChatSurfaceKind,
}
impl ProjectBuilder {
    pub fn channel_event(mut self, preset: TriggerPreset, src: ProjectSource) -> Self {
        self.extensions.presets.insert(preset.id.to_owned(), preset);
        self.resource(resource("trigger-preset", preset.id, src))
    }
    pub fn bind_message(mut self, preset: TriggerPreset, agent: &str, surface: &str) -> Self {
        self.extensions
            .routes
            .push((preset, agent.into(), surface.into()));
        self
    }
}

impl ProjectBuilder {
    pub(crate) fn select_step_body(
        mut self,
        (id, handler): (String, Arc<dyn Tool>),
        source: ProjectSource,
        text_to_text: bool,
    ) -> Self {
        if text_to_text
            && handler.minimum_effect() == Some(crate::Effect::Pure)
            && !handler.requires_approval()
        {
            self.extensions.text_steps.insert(id.clone());
        }
        self.extensions.steps.insert(id.clone(), handler);
        self.step(&id, source)
    }
    pub fn step_body<
        I: DeserializeOwned + JsonSchema + 'static,
        O: Serialize + JsonSchema + 'static,
    >(
        self,
        f: Function<I, O>,
        src: ProjectSource,
    ) -> Self {
        self.select_step_body(
            f.as_tool(&f.name),
            src,
            std::any::TypeId::of::<(I, O)>() == std::any::TypeId::of::<(String, String)>(),
        )
    }
}
impl agent360_core::McpServer for McpServer {
    fn tools(&self) -> Result<Vec<crate::ToolDefinition>> {
        Ok(self
            .tools
            .iter()
            .map(|t| crate::ToolDefinition {
                name: t.name.clone(),
                description: format!("{} · {}", self.id, t.name),
                input_schema: t.input.clone(),
            })
            .collect())
    }
    fn invoke(&self, tool: &str, input: Value, key: &str) -> Result<Value> {
        let public = self
            .public
            .as_ref()
            .ok_or_else(|| Error("MCP operation requires an authorized host transport".into()))?;
        let expected = self
            .tools
            .iter()
            .find(|op| op.name == tool)
            .ok_or_else(|| Error("unknown server operation".into()))?;
        let ops = public.tools()?;
        let mut selected = ops.iter().filter(|t| t.name == tool);
        if selected
            .next()
            .is_none_or(|t| t.input_schema != expected.input)
            || selected.next().is_some()
        {
            return Err(Error("MCP operation contract changed".into()));
        }
        public.invoke(tool, input, key)
    }
}

use crate::services::{Access, Contract, Kind, Plan, Policy};
impl ProjectBuilder {
    pub fn access(mut self, use_: Access) -> Self {
        self.extensions.access.push(use_);
        self
    }
    pub fn execution(mut self, trigger: &str, target: Option<&str>, policy: Policy) -> Self {
        if self
            .extensions
            .policies
            .insert((trigger.into(), target.map(str::to_owned)), policy)
            .is_some()
        {
            self.extensions
                .errors
                .push("duplicate execution policy".into())
        }
        self
    }
}
impl super::registry::Project {
    pub(super) fn service_plan(&self) -> Result<Plan> {
        let ext = &self.extensions;
        let mut plan = Plan {
            routes: ext.policies.clone(),
            access: ext.access.clone(),
            ..Default::default()
        };
        let contract = |ops: &[AppOperation]| {
            ops.iter()
                .map(|op| {
                    Ok((
                        op.name.clone(),
                        Contract {
                            schema: crate::git::digest(&(&op.input, &op.output))?,
                            scopes: if op.scopes.is_empty() {
                                [format!("call.{}", op.name)].into()
                            } else {
                                op.scopes.clone()
                            },
                        },
                    ))
                })
                .collect::<Result<_>>()
        };
        for (id, app) in &ext.apps {
            let key = format!("connected-app/{id}");
            let implementation = ext
                .adapters
                .get(&app.adapter_id)
                .ok_or_else(|| Error("missing app implementation".into()))?
                .clone();
            plan.local.insert(
                key.clone(),
                Arc::new(move |op, v, res, secret| implementation.execute(op, v, res, secret)),
            );
            plan.services.declare(
                Kind::App,
                id,
                &app.adapter_id,
                contract(&app.operations)?,
                &crate::git::digest(&self.declarations[&key].source.text)?,
            )?;
        }
        for (id, server) in &ext.servers {
            if server.public.is_some() {
                continue;
            }
            let key = format!("mcp-server/{id}");
            let dependencies = server
                .needs
                .iter()
                .map(|e| {
                    (
                        &e.app,
                        &plan.services.definitions[&format!("connected-app/{}", e.app)]
                            .target
                            .revision,
                    )
                })
                .collect::<Vec<_>>();
            let revision = crate::git::digest(&(
                self.declarations[&key].source.text,
                &server.needs,
                dependencies,
            ))?;
            plan.services.declare(
                Kind::Server,
                id,
                &server.endpoint,
                contract(&server.tools)?,
                &revision,
            )?;
            for n in &server.needs {
                plan.services.edge(
                    id,
                    &n.app,
                    n.tool.as_deref().unwrap_or("*"),
                    n.scopes.clone(),
                )?;
            }
        }
        for (id, skill) in &ext.skills {
            let skill = skill.clone();
            plan.provide_skill(
                id,
                Arc::new(move |pin, capability, file| {
                    let grant = crate::isolation::Grant::issue(
                        pin,
                        crate::unix_time_ms() + 1000,
                        &["activate", capability],
                    )?;
                    let context = skill.activate(pin, &grant)?;
                    context.authorize(capability)?;
                    Ok(match file {
                        Some(path) => context.resource(path)?,
                        None => context.instructions()?,
                    }
                    .to_owned())
                }),
            );
        }
        let mut seen = BTreeSet::new();
        for a in &plan.access {
            if a.skill.is_none() && !a.files.is_empty() {
                return Err(Error("skill required for resources".into()));
            }
            if !self.declarations.contains_key(&a.owner)
                || !seen.insert((&a.owner, &a.placement, &a.service, &a.operation))
                || !plan
                    .services
                    .get(&a.service)?
                    .contracts
                    .contains_key(&a.operation)
            {
                return Err(Error("invalid service selection".into()));
            }
            if let Some((id, pin)) = &a.skill {
                let skill = self.skill(id)?;
                if skill.version.is_empty()
                    || a.files
                        .iter()
                        .any(|s| !valid(s) || !skill.resources.contains_key(s))
                    || skill.digest()? != *pin
                    || !skill.capabilities.contains(&a.capability())
                {
                    return Err(Error("skill pin or operation mismatch".into()));
                }
            }
        }
        Ok(plan)
    }
}
