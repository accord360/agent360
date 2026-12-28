//! Explicit, project-local composition. Only validated declarations reach a host.
mod agent;
mod managed;
pub use managed::{AgentSandbox, RuntimeWorkspaceView, WorkspaceRuntime};
mod inputs;
pub use inputs::AgentSettings;
pub(crate) mod call_agent;
pub use call_agent::generation_only;
mod roles;
mod routing;
use super::resources::{Binding, Factory};
use crate::*;
pub use agent::{AgentChannel, AgentProcessor, LlmAgent};
pub use routing::{Notification, TriggerKind, WebhookAccess, WorkflowTrigger};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// Compile-time source evidence. Prefer project_source!("agents/helper.rs").
/// Contents are private and never serialized as part of the public index.
#[derive(Clone, Copy)]
pub struct ProjectSource {
    pub(super) path: &'static str,
    pub(super) text: &'static str,
}
impl ProjectSource {
    pub const fn new(path: &'static str, text: &'static str) -> Self {
        Self { path, text }
    }
}

/// Non-executable extensions declare a public schema and explicitly typed dependencies.
pub struct ProjectResource {
    kind: String,
    id: String,
    version: u32,
    source: ProjectSource,
    pub(super) binding: Option<Binding>,
    pub(super) schema: Value,
    pub(super) references: Vec<String>,
    pub(super) writer: Option<SourceWriter>,
    pub(super) reason: Option<String>,
}
impl ProjectResource {
    pub(crate) fn key(&self) -> String {
        format!("{}/{}", self.kind, self.id)
    }
    /// A provider may depend on a named secret field, never on its resolved value.
    pub fn secret_reference(
        id: &str,
        source: ProjectSource,
        field: &settings::EnvField<settings::SecretString>,
    ) -> Result<Self> {
        let name = field.name();
        if name.is_empty()
            || name.len() > 128
            || !name
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c == b'_' || c.is_ascii_digit())
        {
            return Err(Error("invalid logical secret name".into()));
        }
        let mut resource = Self::new("secret-reference", id, source, serde_json::json!({}))
            .read_only("Resolved by the deployment host");
        resource.schema = serde_json::json!({"type":"string","const":name});
        Ok(resource)
    }

    pub fn new(kind: &str, id: &str, source: ProjectSource, schema: Value) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
            version: 1,
            source,
            binding: None,
            schema: public_contract(schema),
            references: vec![],
            writer: None,
            reason: None,
        }
    }
    pub fn version(mut self, version: u32) -> Self {
        self.version = version;
        self
    }
    pub fn requires(mut self, kind: &str, id: &str) -> Self {
        self.references.push(format!("{kind}/{id}"));
        self
    }
    pub fn read_only(mut self, reason: &str) -> Self {
        self.reason = Some(reason.into());
        self.writer = None;
        self
    }
    pub fn writer(mut self, writer: SourceWriter) -> Self {
        self.writer = Some(writer);
        self
    }
}

/// References are resolved by kind within one project, irrespective of declaration order.
pub struct ProjectAgent {
    pub(super) network: bool,
    id: String,
    source: ProjectSource,
    pub(super) prompt: ProjectSource,
    pub(super) model: String,
    pub(super) alternatives: Vec<String>,
    preferred_profile: Option<String>,
    pub(super) sandbox_access: Vec<super::resources::AccessRequest>,
    pub(super) workspace_access: Vec<(String, crate::mounted::Requested)>,
    pub(super) memory: Option<String>,
    tools: Vec<String>,
    pub(super) processors: Vec<String>,
    pub(super) policy: AgentPolicy,
    preset: Option<&'static str>,
    max_calls: Option<usize>,
    call_ceiling: Option<usize>,
    pub(super) route: Option<String>,
    handler: Option<agent::Handler>,
    display: Option<String>,
    pub(super) resources: Vec<String>,
    pub(super) test_model: bool,
}
impl ProjectAgent {
    pub fn new(id: &str, source: ProjectSource, prompt: ProjectSource, model: &str) -> Self {
        Self {
            network: false,
            id: id.into(),
            source,
            prompt,
            model: model.into(),
            alternatives: vec![],
            preferred_profile: None,
            workspace_access: vec![],
            sandbox_access: vec![],
            memory: None,
            tools: vec![],
            processors: vec![],
            policy: Default::default(),
            preset: None,
            max_calls: None,
            call_ceiling: None,
            route: None,
            handler: None,
            display: None,
            resources: vec![],
            test_model: false,
        }
    }
    pub(crate) fn preset(mut self, prefix: &'static str) -> Self {
        self.preset = Some(prefix);
        self
    }
    /// Use a registered message workflow in place of the implicit SDK local chat.
    pub fn on_message(
        mut self,
        workflow: &str,
        handler: fn(AgentOptions) -> AgentRegistration<'static>,
    ) -> Self {
        self.route = Some(workflow.into());
        self.handler = Some(agent::Handler::Registration(handler));
        self
    }
    /// Bind the ordinary model loop without a pass-through handler.
    pub fn message_flow(mut self, workflow: &str) -> Self {
        self.route = Some(workflow.into());
        self.handler = None;
        self
    }
    pub fn display_name(mut self, name: &str) -> Self {
        self.display = Some(name.into());
        self
    }
    pub fn thread_scoped_history(mut self) -> Self {
        self.policy.thread_scoped_history = true;
        self
    }
    pub fn approve_profile(mut self, id: &str) -> Self {
        self.alternatives.push(id.to_owned());
        self
    }
    pub fn require_model(mut self, needs: agent360_core::ModelNeeds) -> Self {
        self.policy.execution.profiles.needs.include(&needs);
        self
    }
    pub fn studio_models(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.policy
            .studio_models
            .extend(ids.into_iter().map(Into::into));
        self
    }
    /// Expose this agent's resolved provider as a direct Studio test target.
    pub fn test_model(mut self) -> Self {
        self.test_model = true;
        self
    }
    /// Declare additional source dependencies used by a custom handler.
    pub fn workspace(
        mut self,
        id: &str,
        access: impl FnOnce(crate::mounted::Requested) -> crate::mounted::Requested,
    ) -> Self {
        self.workspace_access
            .push((id.into(), access(Default::default())));
        self.uses("workspace", id)
    }
    /// Select one file view and its optional command or session permissions as a single usage.
    pub fn sandbox(
        mut self,
        id: &str,
        workspace: &str,
        access: impl FnOnce(crate::mounted::Requested) -> crate::mounted::Requested,
    ) -> Self {
        self.sandbox_access.push(super::resources::AccessRequest {
            step: None,
            workspace: format!("workspace/{workspace}"),
            sandbox: Some(format!("sandbox/{id}")),
            access: access(Default::default()),
        });
        self.uses("workspace", workspace).uses("sandbox", id)
    }
    pub fn uses(mut self, kind: &str, id: &str) -> Self {
        self.resources.push(format!("{kind}/{id}"));
        self
    }
    pub fn tool(mut self, id: &str) -> Self {
        self.tools.push(id.into());
        self
    }
    pub fn surface(mut self, id: &str) -> Self {
        self.policy.surfaces.insert(id.into());
        self
    }
    pub fn tool_policy(mut self, policy: crate::ToolPolicy) -> Self {
        self.policy.execution.tools = policy;
        self
    }
    /// Use this agent's model as a single-hop router over the selected specialists.
    pub fn network(mut self, agents: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.network = true;
        self.policy.allowed_subagents = agents.into_iter().map(Into::into).collect();
        self
    }
    pub fn specialist(mut self, id: &str) -> Self {
        self.policy.allowed_subagents.insert(id.into());
        self
    }
    pub fn memory(mut self, id: &str) -> Self {
        self.memory = Some(id.into());
        self
    }
    pub fn processor(mut self, id: &str) -> Self {
        self.processors.push(id.into());
        self
    }
    pub fn max_model_calls(mut self, max: usize) -> Self {
        self.max_calls = Some(max);
        self
    }

    /// Bound the provider at execution without changing the authored setting.
    pub fn model_call_ceiling(mut self, ceiling: usize) -> Self {
        self.call_ceiling = Some(ceiling);
        self
    }

    fn resolve(&self, declarations: &BTreeMap<String, Declaration>) -> Result<BuiltAgent> {
        let get = |kind: &str, id: &str| lookup(declarations, &self.id, &format!("{kind}/{id}"));
        let Definition::Model(model) = get("model-choice", &self.model)? else {
            return Err(Error(format!("inactive profile {}", self.model)));
        };
        let mut model = model.as_ref().clone();
        if let Some(select) = model.agent_fixtures {
            let fixture = select(&self.id)?;
            model.provider = fixture.provider;
            model.id = fixture.id;
        }
        if let Some(route) = &self.route {
            get("workflow", route)?;
            if self.policy.surfaces.is_empty() {
                return Err(Error(format!("missing inbound surfaces: {}", self.id)));
            }
        }
        for key in &self.resources {
            if !matches!(
                lookup(declarations, &self.id, key)?,
                Definition::Resource(_) | Definition::ReplyPolicy(_)
            ) {
                return Err(Error(format!("expected handler resource: {key}")));
            }
        }
        let mut names = std::collections::BTreeSet::new();
        for (id, access) in &self.workspace_access {
            let Definition::Resource(r) = get("workspace", id)? else {
                return Err(Error("invalid workspace".into()));
            };
            let Some(Binding::Mounted(w)) = &r.binding else {
                return Err(Error("unavailable filesystem".into()));
            };
            if !names.insert(id)
                || !access.commands.is_empty()
                || access.observe
                || access.interact
                || access.inspect
            {
                return Err(Error("invalid workspace access".into()));
            }
            access.validate(w)?;
        }
        let mut runners = std::collections::BTreeSet::new();
        for bound in &self.sandbox_access {
            let id = bound
                .sandbox
                .as_deref()
                .ok_or_else(|| Error("missing sandbox".into()))?;
            if !runners.insert(id) {
                return Err(Error("ambiguous sandbox".into()));
            }
            let find = |key: &str| match lookup(declarations, &self.id, key)? {
                Definition::Resource(r) => r
                    .binding
                    .as_ref()
                    .ok_or_else(|| Error("missing typed binding".into())),
                _ => Err(Error("wrong resource kind".into())),
            };
            let (Binding::Execution(d), Binding::Mounted(w)) = (find(id)?, find(&bound.workspace)?)
            else {
                return Err(Error("invalid Sandbox view".into()));
            };
            bound.validate(w, d)?;
        }
        let mut policy = self.policy.clone();
        for key in &policy.surfaces {
            get("surface", key)?;
        }
        for key in &policy.allowed_subagents {
            get("agent", key)?;
        }
        if let Some(key) = &self.memory {
            let Definition::Memory(memory) = get("memory-policy", key)? else {
                unreachable!()
            };
            if let Some(facts) = &memory.facts {
                for name in facts.names() {
                    if declarations.contains_key(&format!("tool/{name}"))
                        || self.tools.iter().any(|n| n == name)
                    {
                        return Err(Error(format!(
                            "agent/{}/memory/{key}: conflicting tool/{name}",
                            self.id
                        )));
                    }
                }
            }
            memory.apply(&mut policy);
        }
        if let Some(defaults) = &model.profile {
            let profiles = &mut policy.execution.profiles;
            let selected = match &self.preferred_profile {
                None => &self.model,
                Some(name) if name == &self.model => &self.model,
                Some(name) if !self.alternatives.contains(name) => {
                    return Err(Error(format!("unapproved preferred profile {name}")));
                }
                Some(name) if matches!(get("model-choice", name)?, Definition::InactiveProfile) => {
                    &self.model
                }
                Some(name) => name,
            };
            profiles.default = selected.clone();
            profiles.tools = self.tools.clone();
            for name in std::iter::once(&self.model).chain(&self.alternatives) {
                let Definition::Model(other) = get("model-choice", name)? else {
                    continue;
                };
                let other = if name == &self.model {
                    &model
                } else {
                    other.as_ref()
                };
                let p = other
                    .profile
                    .as_ref()
                    .ok_or_else(|| Error(format!("expected named profile {name}")))?;
                if !Arc::ptr_eq(&other.provider, &model.provider) || defaults.binding != p.binding {
                    return Err(Error(format!("different provider binding for {name}")));
                }
                let b = agent360_application::ProfileBinding {
                    model: other.id.clone(),
                    options: other.options.clone(),
                    needs: p.needs.clone(),
                    binding: p
                        .binding
                        .clone()
                        .unwrap_or_else(|| other.provider.descriptor().id.into()),
                    calls: other.deployment.as_ref().map_or(usize::MAX, |p| p.0),
                    tokens: p.tokens,
                    client: other.provider.clone(),
                };
                if profiles.entries.insert(name.clone(), b).is_some() {
                    return Err(Error(format!("duplicate profile {name}")));
                }
            }
            let primary = profiles
                .candidate(
                    selected,
                    self.max_calls
                        .unwrap_or(8)
                        .min(self.call_ceiling.unwrap_or(usize::MAX)),
                    false,
                )
                .map_err(|reason| {
                    Error(format!("model profile {selected} unavailable: {reason}"))
                })?;
            profiles.initial = primary.selection();
            model.id = primary.model;
            model.options = primary.options;
        } else if !self.alternatives.is_empty() || self.preferred_profile.is_some() {
            return Err(Error("approved profiles require a named default".into()));
        }
        for key in &self.processors {
            let processor = match get("processor", key)? {
                Definition::ModelProcessor(wrap) => {
                    model.provider = wrap(model.provider);
                    continue;
                }
                Definition::Processor(processor) => processor,
                _ => return Err(Error(format!("invalid processor {key}"))),
            };
            let processor = processor.clone();
            policy
                .execution
                .processors
                .push(move |stage, frame: Frame<'_>| processor.apply(stage, frame));
        }
        if self.network {
            if policy.allowed_subagents.is_empty()
                || policy.allowed_subagents.contains(&self.id)
                || self.handler.is_some()
                || !self.tools.is_empty()
                || !policy.execution.processors.is_empty()
            {
                return Err(Error(
                    "network requires distinct specialists and an unmodified router".into(),
                ));
            }
            policy.strategy = crate::AgentStrategy::Router {
                provider: format!("network-{}", self.id),
                model: model.id.clone(),
            };
        }
        let mut agent = AgentBuilder::new(&self.id)
            .instructions(match self.preset {
                Some(instructions) => format!("{instructions}\n{}", self.prompt.text),
                None if self.route.is_some() => self.prompt.text.trim_end().to_owned(),
                None => self.prompt.text.to_owned(),
            })
            .model(model)
            .policy(policy);
        if let Some(limit) = self.max_calls {
            if limit == 0 || self.call_ceiling == Some(0) {
                return Err(Error("invalid model call budget".into()));
            }
            agent = agent.max_model_calls(limit.min(self.call_ceiling.unwrap_or(limit)));
        } else if self.call_ceiling.is_some() {
            return Err(Error(
                "a model ceiling requires an explicit call budget".into(),
            ));
        }
        for id in &self.tools {
            let Definition::Tool(tool) = get("tool", id)? else {
                unreachable!()
            };
            agent = agent.shared_tool(tool.clone());
        }
        agent.build()
    }
}

pub type ModelProcessor = fn(Arc<dyn ModelProvider>) -> Arc<dyn ModelProvider>;
pub type ReplyPolicy = agent360_application::messaging::SharedPolicy;

/// A reviewed webhook or schedule bound to a registered workflow.
pub struct ProjectTrigger {
    pub id: String,
    pub trigger: Trigger,
    pub workflow: String,
    pub source: ProjectSource,
    pub routes: ProjectSource,
}
pub(super) enum Definition {
    InactiveProfile,
    ModelProcessor(ModelProcessor),
    ReplyPolicy(ReplyPolicy),
    Storage(ProjectStorage, Option<crate::StoragePlan>),
    Trigger(ProjectTrigger, bool),
    Notification(NotificationRoute, messaging::NotificationWebhook),
    Agent(Box<ProjectAgent>),
    Tool(Arc<dyn Tool>),
    Model(Box<Model>),
    Surface(ChatSurface),
    Workflow(Graph),
    Step(String, bool),
    Processor(Arc<dyn Processor>),
    Memory(ProjectMemory),
    Resource(ProjectResource),
}
pub(super) struct Declaration {
    pub(super) source: ProjectSource,
    pub(super) value: Definition,
}
fn lookup<'a>(
    declarations: &'a BTreeMap<String, Declaration>,
    owner: &str,
    key: &str,
) -> Result<&'a Definition> {
    declarations.get(key).map(|d| &d.value).ok_or_else(|| {
        let actual = declarations
            .keys()
            .find(|k| k.split_once('/').map(|p| p.1) == key.split_once('/').map(|p| p.1));
        match actual {
            Some(other) => Error(format!(
                "{owner}: wrong reference kind, expected {key}, found {other}"
            )),
            None => Error(format!("{owner}: missing registration {key}")),
        }
    })
}

type LateSelection = Box<dyn FnOnce(ProjectBuilder, &dyn std::any::Any) -> Result<ProjectBuilder>>;
pub struct ProjectBuilder {
    resumable_streams: bool,
    attachments: BTreeMap<String, (&'static str, &'static str)>,
    pub(crate) identity: Option<crate::Identity>,
    owned_workspaces: BTreeMap<String, managed::OwnedWorkspace>,
    runtimes: BTreeMap<String, Arc<WorkspaceRuntime>>,
    route_locations: RouteLocations,
    pub(crate) alternate_profiles: std::collections::BTreeSet<String>,
    pub(crate) profile_inputs: BTreeMap<String, Vec<String>>,
    workflow_symbols: BTreeMap<&'static str, &'static str>,
    pub(crate) signals: Option<crate::Observability>,
    pending: Vec<(&'static str, LateSelection)>,
    pub(super) extensions: super::extensions::Extensions,
    id: String,
    pub(super) source: ProjectSource,
    pub(super) declarations: Vec<(String, Declaration)>,
    pub(crate) optional_workflows: BTreeMap<&'static str, crate::authoring::OptionalWorkflow>,
    workflow_inputs: BTreeMap<&'static str, Box<dyn std::any::Any>>,
    review: bool,
    routing: routing::Routing,
    pub(crate) table_plan: Option<crate::StoragePlan>,
    pub(super) factories: Vec<(Factory, ProjectSource)>,
}
type RouteLocations = BTreeMap<&'static str, (u32, &'static str, &'static str)>;
impl ProjectBuilder {
    /// Disable reply journaling and output cursor access without disabling generation.
    pub fn resumable_streams(mut self, enabled: bool) -> Self {
        self.resumable_streams = enabled;
        self
    }
    #[doc(hidden)]
    pub fn pair_source(
        mut self,
        id: &'static str,
        line: u32,
        trigger: &'static str,
        target: &'static str,
    ) -> Self {
        self.route_locations.insert(id, (line, trigger, target));
        self
    }
    #[doc(hidden)]
    pub fn workflow_source(mut self, id: &'static str, symbol: &'static str) -> Self {
        self.workflow_symbols.insert(id, symbol);
        self
    }
    fn add(mut self, kind: &str, id: &str, source: ProjectSource, value: Definition) -> Self {
        self.declarations
            .push((format!("{kind}/{id}"), Declaration { source, value }));
        self
    }
    pub(crate) fn inactive_profile(self, id: &str, source: ProjectSource) -> Self {
        self.add("model-choice", id, source, Definition::InactiveProfile)
    }
    pub fn model(self, id: &str, model: Model, source: ProjectSource) -> Self {
        self.add(
            "model-choice",
            id,
            source,
            Definition::Model(Box::new(model)),
        )
    }
    pub fn tool(self, (name, tool): (String, Arc<dyn Tool>), source: ProjectSource) -> Self {
        self.add("tool", &name, source, Definition::Tool(tool))
    }
    pub fn agent(self, agent: ProjectAgent) -> Self {
        self.add(
            "agent",
            &agent.id.clone(),
            agent.source,
            Definition::Agent(Box::new(agent)),
        )
    }
    pub fn surface(self, id: &str, surface: ChatSurface, source: ProjectSource) -> Self {
        self.add("surface", id, source, Definition::Surface(surface))
    }
    pub fn processor(
        self,
        id: &str,
        processor: impl Processor + 'static,
        source: ProjectSource,
    ) -> Self {
        self.add(
            "processor",
            id,
            source,
            Definition::Processor(Arc::new(processor)),
        )
    }
    pub fn model_processor(self, id: &str, wrap: ModelProcessor, source: ProjectSource) -> Self {
        self.add("processor", id, source, Definition::ModelProcessor(wrap))
    }
    pub fn reply_policy(self, id: &str, policy: ReplyPolicy, source: ProjectSource) -> Self {
        self.add("policy", id, source, Definition::ReplyPolicy(policy))
    }
    /// Register one portable policy and its deferred adapter factory.
    pub fn registered_storage(
        self,
        requirements: ProjectStorage,
        plan: crate::StoragePlan,
        source: ProjectSource,
    ) -> Self {
        self.add(
            "storage",
            requirements.id,
            source,
            Definition::Storage(requirements, Some(plan)),
        )
    }
    pub fn storage(self, requirements: ProjectStorage, source: ProjectSource) -> Self {
        self.add(
            "storage",
            requirements.id,
            source,
            Definition::Storage(requirements, None),
        )
    }
    pub fn triggers(mut self, routes: impl IntoIterator<Item = ProjectTrigger>) -> Self {
        for route in routes {
            self = self.add(
                "trigger",
                &route.id.clone(),
                route.source,
                Definition::Trigger(route, false),
            );
        }
        self
    }
    pub fn notification(
        self,
        route: NotificationRoute,
        hook: messaging::NotificationWebhook,
        source: ProjectSource,
    ) -> Self {
        self.add(
            "notification",
            &hook.sink.clone(),
            source,
            Definition::Notification(route, hook),
        )
    }
    pub fn memory(self, memory: ProjectMemory, source: ProjectSource) -> Self {
        self.add(
            "memory-policy",
            &memory.id.clone(),
            source,
            Definition::Memory(memory),
        )
    }
    /// Register ownership of a reusable TypedStep::definition. Graphs own placements.
    pub fn step(self, id: &str, source: ProjectSource) -> Self {
        self.named_step(id, id, source)
    }
    /// Keep an existing durable schema identity while giving it a portable source key.
    pub fn named_step(self, id: &str, definition: &str, source: ProjectSource) -> Self {
        self.add(
            "step-definition",
            id,
            source,
            Definition::Step(definition.into(), false),
        )
    }
    pub(crate) fn selected_builtin(self, id: &'static str, source: Option<ProjectSource>) -> Self {
        let source = source.unwrap_or(self.source);
        self.add(
            "step-definition",
            id,
            source,
            Definition::Step(
                if id == call_agent::KEY {
                    call_agent::SCHEMA
                } else {
                    id
                }
                .into(),
                true,
            ),
        )
    }
    pub fn workflow(self, graph: Graph, source: ProjectSource) -> Self {
        self.add(
            "workflow",
            &graph.id.clone(),
            source,
            Definition::Workflow(graph),
        )
    }
    /// Include an explicitly registered runtime module in reviewed source
    /// evidence without making the module editable or executing it.
    pub fn support(self, id: &str, source: ProjectSource) -> Self {
        self.resource(
            ProjectResource::new("registration", id, source, serde_json::json!({}))
                .read_only("Reviewed project startup component"),
        )
    }
    pub fn resource(self, resource: ProjectResource) -> Self {
        self.add(
            &resource.kind.clone(),
            &resource.id.clone(),
            resource.source,
            Definition::Resource(resource),
        )
    }

    pub(crate) fn on_binding<T: 'static>(
        mut self,
        name: &'static str,
        resolve: impl FnOnce(Self, &T) -> Result<Self> + 'static,
    ) -> Self {
        self.pending.push((
            name,
            Box::new(move |project, input| {
                let value = input
                    .downcast_ref::<T>()
                    .ok_or_else(|| Error(format!("{name}: wrong deployment binding")))?;
                resolve(project, value)
            }),
        ));
        self
    }

    /// Resolve only the references explicitly requested by the selected components.
    pub fn bind_deployment<T: 'static>(mut self, input: &T) -> Result<Self> {
        for (_, select) in std::mem::take(&mut self.pending) {
            self = select(self, input)?;
        }
        Ok(self)
    }
    pub fn application_key(&self) -> &str {
        &self.id
    }
    /// Read the selected storage policy before opening a store or building a graph.
    pub fn startup_storage(&self, tables: bool) -> Result<crate::StoragePlan> {
        let mut plans = self.declarations.iter().filter_map(|(_, d)| match d.value {
            Definition::Storage(_, plan) => Some(plan),
            _ => None,
        });
        let base = plans
            .next()
            .flatten()
            .ok_or_else(|| Error("a selected storage plan is required".into()))?;
        if plans.next().is_some() {
            return Err(Error("ambiguous storage plans".into()));
        }
        let plan = if tables {
            self.table_plan
                .filter(|p| p.id == base.id)
                .ok_or_else(|| Error("missing table storage plan".into()))?
        } else {
            base
        };
        plan.validate()?;
        Ok(plan)
    }

    /// Trusted host input for one explicitly selected, opt-in workflow. It is
    /// consumed once during assembly, never serialized into a source record.
    pub fn with_workflow_input<T: 'static>(mut self, name: &'static str, input: T) -> Result<Self> {
        if self.workflow_inputs.insert(name, Box::new(input)).is_some() {
            return Err(Error(format!("duplicate workflow input: {name}")));
        }
        Ok(self)
    }
    pub fn require_review(mut self, required: bool) -> Self {
        self.review |= required;
        self
    }
    /// Exercise application validation on a private store. Explicitly supplied
    /// initialization runs only after all selections and source metadata validate.
    pub fn build(self) -> Result<Project> {
        self.assemble(None)
    }

    /// Reject drift before any explicitly permitted initialization can run.
    pub fn build_verified(self, hashes: &BTreeMap<String, String>) -> Result<Project> {
        self.assemble(Some(hashes))
    }

    fn assemble(mut self, evidence: Option<&BTreeMap<String, String>>) -> Result<Project> {
        if let Some((name, _)) = self.pending.first() {
            return Err(Error(format!("{name}: missing deployment binding")));
        }
        if !valid_id(&self.id)
            || self.id.contains('.')
            || self.source.path != "src/agent360_src/project.rs"
        {
            return Err(Error("invalid project ID or project.rs owner".into()));
        }
        let mut inactive = std::collections::BTreeSet::new();
        for (name, prepare) in std::mem::take(&mut self.optional_workflows) {
            let input = self.workflow_inputs.remove(name);
            if input.is_none() {
                inactive.insert(name);
            }
            self = prepare(self, input)?;
        }
        if let Some(name) = self.workflow_inputs.keys().next() {
            return Err(Error(format!("unselected optional workflow: {name}")));
        }
        self.resolve_workspace_owners()?;
        ProjectBindings::new(&self.id, &self.declarations).validate()?;
        let mut setup = vec![];
        let mut scopes = BTreeMap::new();
        let mut workflow_resources = BTreeMap::new();
        let mut workspace_usage = BTreeMap::new();
        for (factory, source) in std::mem::take(&mut self.factories) {
            let mut bindings = ProjectBindings::new(&self.id, &self.declarations);
            bindings.review = self.review;
            let graph = factory(&mut bindings)?;
            scopes.insert(graph.id.clone(), bindings.scope.clone());
            setup.append(&mut bindings.setup);
            for usage in &bindings.usages {
                if usage
                    .step
                    .as_ref()
                    .is_some_and(|id| !graph.nodes.contains_key(id))
                {
                    return Err(Error("unknown resource placement".into()));
                }
            }
            workspace_usage.insert(
                format!("workflow/{}", graph.id),
                std::mem::take(&mut bindings.usages),
            );
            let references = bindings.references();
            if !references.is_empty() {
                workflow_resources.insert(format!("workflow/{}", graph.id), references);
            }
            self = self.workflow(graph, source);
        }
        if let Some(plan) = self.table_plan
            && workflow_resources
                .values()
                .flatten()
                .any(|key| key.starts_with("table/"))
        {
            for (_, d) in &mut self.declarations {
                if let Definition::Storage(store, binding) = &mut d.value
                    && store.id == plan.id
                {
                    *binding = Some(plan);
                }
            }
        }
        self = self.resolve_routes()?;
        let mut declarations = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let mut step_keys = BTreeMap::new();
        let mut check = |source: ProjectSource, ext: &str| -> Result<()> {
            if !valid_source_path(source.path)
                || !source.path.ends_with(ext)
                || sources
                    .insert(source.path, source.text)
                    .is_some_and(|text| text != source.text)
            {
                return Err(Error(format!(
                    "unsafe or conflicting project source: {}",
                    source.path
                )));
            }
            Ok(())
        };
        check(self.source, ".rs")?;
        for (key, entry) in self.declarations {
            let (kind, id) = key.split_once('/').unwrap();
            if !valid_id(id)
                || kind.len() > 64
                || !kind.starts_with(|c: char| c.is_ascii_lowercase())
                || !kind.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
            {
                return Err(Error(format!("invalid component identity: {key}")));
            }
            let mut ext = ".rs";
            match &entry.value {
                Definition::Resource(resource) => {
                    if matches!(
                        kind,
                        "storage"
                            | "agent"
                            | "tool"
                            | "surface"
                            | "workflow"
                            | "model-choice"
                            | "memory-policy"
                            | "processor"
                            | "step-definition"
                            | "agent-tool"
                            | "step"
                            | "prompt"
                            | "model"
                            | "memory"
                            | "application"
                            | "binding"
                            | "route"
                            | "provider"
                            | "executor"
                            | "trigger"
                            | "step-schema"
                            | "surface-option"
                            | "notification"
                            | "delivery"
                            | "mcp"
                    ) {
                        return Err(Error(format!("reserved component kind: {key}")));
                    }
                    if resource.version != 1 {
                        return Err(Error(format!(
                            "unsupported version {} for {key}",
                            resource.version
                        )));
                    }
                    ext = match resource.writer {
                        Some(SourceWriter::Json | SourceWriter::Trigger) => ".json",
                        Some(SourceWriter::Settings) => "/settings/studio.json",
                        Some(SourceWriter::RoutePair) => {
                            return Err(Error("route editing requires a compiled pair".into()));
                        }
                        Some(SourceWriter::Rust) => ".rs",
                        Some(SourceWriter::Markdown) => {
                            return Err(Error(format!("Markdown requires a prompt: {key}")));
                        }
                        None => "",
                    };
                }
                Definition::Step(name, builtin) => {
                    if (id.starts_with("sdk.") || name.starts_with("sdk.")) && !builtin {
                        return Err(Error(format!("reserved SDK step identity: {id}")));
                    }
                    if name.trim().is_empty()
                        || step_keys.insert(name.clone(), key.clone()).is_some()
                    {
                        return Err(Error(format!("invalid or duplicate shared step: {name}")));
                    }
                }
                Definition::Trigger(t, inline) => {
                    if !matches!(t.trigger, Trigger::Cron { .. } | Trigger::Webhook) {
                        return Err(Error(format!("invalid trigger {key}")));
                    }
                    if !inline {
                        check(t.routes, ".json")?;
                        ext = ".json";
                    }
                }
                Definition::Model(model) => model.validate_profile(&key)?,
                Definition::Agent(agent) => check(agent.prompt, ".md")?,
                Definition::Tool(tool) if tool.definition().name != id => {
                    return Err(Error(format!("tool identity mismatch: {key}")));
                }
                _ => {}
            }
            check(entry.source, ext)?;
            if declarations.insert(key.clone(), entry).is_some() {
                return Err(Error(format!("duplicate registration: {key}")));
            }
        }
        validate_construction(&declarations)?;
        // Resolve provider ceilings by model owner after all forward references are collected.
        let limits: BTreeMap<_, _> = declarations
            .iter()
            .filter_map(|(key, d)| match &d.value {
                Definition::Model(model) => model
                    .deployment
                    .as_ref()
                    .map(|limits| (key.clone(), limits.clone())),
                _ => None,
            })
            .collect();
        for d in declarations.values_mut() {
            if let Definition::Agent(agent) = &mut d.value
                && let Some((ceiling, alternatives)) =
                    limits.get(&format!("model-choice/{}", agent.model))
            {
                agent.call_ceiling = Some(agent.call_ceiling.map_or(*ceiling, |c| c.min(*ceiling)));
                if agent.policy.studio_models.is_empty() {
                    agent.policy.studio_models = alternatives.clone();
                } else if !agent.policy.studio_models.is_subset(alternatives) {
                    return Err(Error("unapproved model alternative".into()));
                }
            }
        }
        let mut agents = vec![];
        for (key, entry) in &declarations {
            match &entry.value {
                Definition::Agent(agent) => agents.push(agent.resolve(&declarations)?),
                Definition::Trigger(t, inline) => {
                    let target = lookup(&declarations, key, &format!("workflow/{}", t.workflow))?;
                    if *inline
                        && matches!(t.trigger, Trigger::Cron { .. })
                        && let Definition::Workflow(graph) = target
                    {
                        graph
                            .input
                            .validate(&serde_json::json!({"scheduled_at":0}))
                            .map_err(|_| {
                                Error(format!(
                                    "{key}: workflow/{} must accept a scheduled_at timestamp",
                                    t.workflow
                                ))
                            })?;
                    }
                }
                Definition::Notification(..) => {
                    lookup(&declarations, key, "step-definition/sdk.notify-group")?;
                }
                Definition::Workflow(graph) => {
                    call_agent::validate(graph, scopes.get(&graph.id))?;
                    if inactive.contains(graph.id.as_str()) {
                        return Err(Error(format!("duplicate inactive workflow: {}", graph.id)));
                    }
                    for node in graph.nodes.values() {
                        if let Some(s) = agent360_application::messaging::builtin(node) {
                            lookup(
                                &declarations,
                                key,
                                &format!("step-definition/{}", s.kind.id()),
                            )?;
                        }
                        if !valid_id(&node.id) {
                            return Err(Error(format!(
                                "invalid step identity in {key}: {}",
                                node.id
                            )));
                        }
                        if let Some(id) = shared_step(node)
                            && !step_keys.contains_key(id)
                        {
                            return Err(Error(format!(
                                "{key}: missing registration step-definition/{id}"
                            )));
                        }
                    }
                }
                _ => {}
            }
        }
        self.extensions.validate()?;
        roles::validate(&declarations, &self.extensions)?;
        let project = Project {
            resumable_streams: self.resumable_streams,
            identity: self.identity,
            runtimes: self.runtimes,
            route_locations: self.route_locations,
            alternate_profiles: self.alternate_profiles,
            profile_inputs: self.profile_inputs,
            workflow_symbols: self.workflow_symbols,
            signals: self.signals,
            instance: Arc::new(()),
            extensions: self.extensions,
            id: self.id,
            declarations,
            agents,
            step_keys,
            workflow_resources,
            workspace_usage,
            source: self.source,
        };
        project.validate_workspace_runtimes()?;
        if let Some(hashes) = evidence {
            project.compiled_sources(hashes)?;
        } else {
            project.source_index()?;
        }
        for init in setup {
            init()?;
        }
        Ok(project)
    }
}
// Construction edges exclude runtime dispatch (an agent and its message workflow
// can legitimately refer to one another). Reject cycles before building the host.
fn validate_construction(declarations: &BTreeMap<String, Declaration>) -> Result<()> {
    let mut edges = BTreeMap::new();
    let mut store = None;
    for (key, d) in declarations {
        let deps = match &d.value {
            Definition::Storage(s, plan) => {
                if let Some(plan) = plan {
                    plan.validate()?;
                    let has = |role| plan.roles.iter().any(|(r, _)| *r == role);
                    if plan.id != s.id
                        || has(crate::StorageRole::Conversations) != s.capabilities.conversations
                        || has(crate::StorageRole::Memory) != s.capabilities.memory
                    {
                        return Err(Error(
                            "storage roles do not match declared capabilities".into(),
                        ));
                    }
                }
                if store.replace(s.id).is_some() {
                    return Err(Error("multiple primary stores".into()));
                }
                vec![]
            }
            Definition::Memory(m) => {
                let target = format!("storage/{}", m.storage);
                let Definition::Storage(s, _) = lookup(declarations, key, &target)? else {
                    return Err(Error(format!("invalid store for {key}")));
                };
                m.validate(s.capabilities)?;
                vec![target]
            }
            Definition::Resource(r) => {
                if matches!(r.kind.as_str(), "table" | "sandbox" | "workspace")
                    && r.binding.is_none()
                {
                    return Err(Error(format!("missing typed resource {key}")));
                }
                for dep in &r.references {
                    lookup(declarations, key, dep)?;
                }
                if r.schema.get("type").is_none()
                    && !matches!(
                        r.kind.as_str(),
                        "configuration" | "registration" | "fixtures" | "settings" | "recovery"
                    )
                {
                    return Err(Error(format!("missing typed contract for {key}")));
                }
                r.references.clone()
            }
            Definition::Agent(a) => a
                .resources
                .iter()
                .cloned()
                .chain(
                    a.policy
                        .allowed_subagents
                        .iter()
                        .map(|k| format!("agent/{k}")),
                )
                .collect(),
            _ => vec![],
        };
        edges.insert(key.as_str(), deps);
    }
    while !edges.is_empty() {
        let ready: Vec<_> = edges
            .iter()
            .filter(|(_, deps)| deps.iter().all(|d| !edges.contains_key(d.as_str())))
            .map(|(&key, _)| key)
            .collect();
        if ready.is_empty() {
            return Err(Error(format!(
                "cyclic component dependency: {}",
                edges.keys().copied().collect::<Vec<_>>().join(", ")
            )));
        }
        for key in ready {
            edges.remove(key);
        }
    }
    Ok(())
}

pub(super) fn shared_step(node: &Node) -> Option<&str> {
    if agent360_application::messaging::builtin(node).is_some() {
        None
    } else {
        node.task.definition_id()
    }
}
fn valid_id(id: &str) -> bool {
    id.split('.').all(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    })
}

/// A validated, immutable registration plan. It never scans a directory for components.
pub struct Project {
    resumable_streams: bool,
    pub(crate) identity: Option<crate::Identity>,
    runtimes: BTreeMap<String, Arc<WorkspaceRuntime>>,
    pub(super) route_locations: RouteLocations,
    pub(super) alternate_profiles: std::collections::BTreeSet<String>,
    pub(super) profile_inputs: BTreeMap<String, Vec<String>>,
    pub(super) workflow_symbols: BTreeMap<&'static str, &'static str>,
    signals: Option<crate::Observability>,
    instance: Arc<()>,
    pub(super) extensions: super::extensions::Extensions,
    pub(super) id: String,
    pub(super) source: ProjectSource,
    pub(super) declarations: BTreeMap<String, Declaration>,
    agents: Vec<BuiltAgent>,
    pub(super) workspace_usage: BTreeMap<String, Vec<super::resources::AccessRequest>>,
    pub(super) workflow_resources: BTreeMap<String, Vec<String>>,
    pub(super) step_keys: BTreeMap<String, String>,
}
impl Project {
    pub fn builder(id: &str, source: ProjectSource) -> ProjectBuilder {
        ProjectBuilder {
            attachments: Default::default(),
            runtimes: Default::default(),
            resumable_streams: true,
            identity: None,
            owned_workspaces: Default::default(),
            id: id.into(),
            source,
            extensions: Default::default(),
            pending: vec![],
            route_locations: Default::default(),
            alternate_profiles: Default::default(),
            profile_inputs: Default::default(),
            workflow_symbols: Default::default(),
            signals: None,
            declarations: vec![],
            factories: vec![],
            table_plan: None,
            optional_workflows: Default::default(),
            workflow_inputs: Default::default(),
            review: false,
            routing: Default::default(),
        }
    }
    pub fn function(&self, id: &str) -> Result<&dyn Tool> {
        self.extensions
            .functions
            .get(id)
            .map(AsRef::as_ref)
            .ok_or_else(|| Error("unknown function".into()))
    }
    pub fn skill(&self, id: &str) -> Result<&isolation::Skill> {
        self.extensions
            .skills
            .get(id)
            .ok_or_else(|| Error("unknown skill".into()))
    }
    pub fn source_path(&self) -> &str {
        self.source.path
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Authored identities only. Use Host::registry for executable discovery.
    pub fn components(&self) -> impl ExactSizeIterator<Item = &str> {
        self.declarations.keys().map(String::as_str)
    }
    fn builder_for_host(&self) -> ApplicationBuilder {
        let mut builder = ApplicationBuilder::new(&self.id);
        for agent in &self.agents {
            if self.agent_config(&agent.agent.name).route.is_none() {
                builder = builder.agent(agent.clone());
            }
        }
        for (key, entry) in &self.declarations {
            match &entry.value {
                Definition::Surface(surface) => {
                    builder = builder.surface(key.split_once('/').unwrap().1, surface.clone())
                }
                Definition::Workflow(graph) => builder = builder.workflow(graph.clone()),
                _ => {}
            }
        }
        builder
    }
    pub(super) fn studio_provider_key(&self, id: &str, agent: &ProjectAgent) -> String {
        if self.agents.iter().any(|built| {
            let other = &built.agent.name;
            other != id
                && self.agent_config(other).test_model
                && self.agent_config(other).model == agent.model
        }) {
            format!("{}-{id}", agent.model)
        } else {
            agent.model.clone()
        }
    }
    fn agent_config(&self, id: &str) -> &ProjectAgent {
        let Definition::Agent(a) = &self.declarations[&format!("agent/{id}")].value else {
            unreachable!()
        };
        a
    }
    pub fn observability(&self) -> Option<crate::Observability> {
        self.signals
    }
    pub fn storage_plan(&self) -> Option<crate::StoragePlan> {
        self.declarations.values().find_map(|d| match d.value {
            Definition::Storage(_, plan) => plan,
            _ => None,
        })
    }
    pub fn storage_requirements(&self) -> Option<StorageCapabilities> {
        self.storage_component().map(|s| s.capabilities)
    }
    pub fn storage_component(&self) -> Option<ProjectStorage> {
        self.declarations.values().find_map(|d| match d.value {
            Definition::Storage(s, _) => Some(s),
            _ => None,
        })
    }
    fn install<S>(
        &self,
        mut config: ApplicationConfig<'static, S>,
    ) -> Result<ApplicationConfig<'static, S>> {
        config.runtime.resumable_streams &= self.resumable_streams;
        config.runtime.source_defaults = self.reviewed_settings()?;
        config.runtime.authored = self.authored()?;
        config.runtime.selected = self.selected()?;
        for built in &self.agents {
            let id = &built.agent.name;
            let agent = self.agent_config(id);
            if let (Some(limit), Some(ceiling)) = (agent.max_calls, agent.call_ceiling) {
                config
                    .runtime
                    .declared_call_limits
                    .insert(id.clone(), limit);
                config.runtime.call_ceilings.insert(id.clone(), ceiling);
            }
            if let crate::AgentStrategy::Router { provider, .. } = &built.agent.policy.strategy {
                config
                    .providers
                    .push((provider.clone(), built.provider.clone()));
            }
            if agent.test_model {
                // A shared profile can have different processors on each agent.
                let target = self.studio_provider_key(id, agent);
                config
                    .runtime
                    .studio_model_providers
                    .insert(id.clone(), target.clone());
                config.providers.push((target, built.provider.clone()));
            }
            if let Some(flow) = &agent.route {
                let mut registration = match agent.handler {
                    Some(agent::Handler::Registration(handler)) => {
                        handler(built.clone().into_options())
                    }
                    Some(agent::Handler::Workspace(handler, description, command)) => {
                        let runtime = self.agent_runtime(id, agent)?;
                        function_authoring::function_agent(
                            function_authoring::component_metadata::<String, String>(
                                id,
                                description,
                            ),
                            built.clone().into_options(),
                            move |input: String, ctx| {
                                if let Some((prefix, ordinary)) = command {
                                    if ctx.invocation.review_evidence.is_none() {
                                        let envelope;
                                        let current = if ctx.invocation.selected_context_envelope {
                                            envelope = serde_json::from_str::<Value>(&input)
                                                .map_err(|_| {
                                                    Error("invalid agent context".into())
                                                })?;
                                            envelope["current"].as_str().ok_or_else(|| {
                                                Error("missing current message".into())
                                            })?
                                        } else {
                                            &input
                                        };
                                        if let Some(draft) = current.strip_prefix(prefix) {
                                            return runtime.invoke(draft.to_owned(), ctx, handler);
                                        }
                                    }
                                    return ordinary(input, ctx);
                                }
                                runtime.invoke(input, ctx, handler)
                            },
                        )
                    }
                    Some(agent::Handler::Message(handler, description)) => {
                        function_authoring::function_agent(
                            function_authoring::component_metadata::<String, String>(
                                id,
                                description,
                            ),
                            built.clone().into_options(),
                            handler,
                        )
                    }
                    None => built.clone().registration(),
                };
                if registration.key() != id {
                    return Err(Error(format!("handler identity mismatch: {id}")));
                }
                if let Some(name) = &agent.display {
                    registration.agent_mut().name = name.clone();
                }
                config.agents.push(registration);
                config.register_agent_message_workflow(id, flow);
            }
        }
        for (key, entry) in &self.declarations {
            let id = key.split_once('/').unwrap().1;
            match &entry.value {
                Definition::Tool(tool) => config.tools.push((id.into(), tool.clone())),
                Definition::ReplyPolicy(policy) => {
                    if config.private_reply_policy.replace(*policy).is_some() {
                        return Err(Error("multiple private reply policies".into()));
                    }
                }
                Definition::Trigger(t, _) => {
                    config.triggers.push((id.into(), t.trigger.clone()));
                    config.triggered_workflows.push(TriggeredWorkflow {
                        trigger: id.into(),
                        target: None,
                        workflow: t.workflow.clone(),
                        translate: Ok,
                    });
                }
                Definition::Notification(route, hook) => {
                    config.notification_sinks.push((id.into(), route.clone()));
                    config.notification_webhooks.push(hook.clone());
                }
                _ => {}
            }
        }
        Ok(config)
    }
    /// Stage the project against the launcher's run store. The host supplies state adapters.
    pub fn launch_config(&self, store: LaunchStore) -> Result<LaunchConfig> {
        self.install(self.builder_for_host().run_store(store).into_config()?)
    }
    /// Check the actual handles before installing any agent's memory policy.
    pub fn bind_launch_storage(&self, host: &LaunchConfig) -> Result<LaunchConfig> {
        let capabilities = StorageCapabilities {
            conversations: host.conversation_store.is_some(),
            memory: host.memory_store.is_some(),
        };
        for declaration in self.declarations.values() {
            if let Definition::Memory(memory) = &declaration.value {
                memory.validate(capabilities)?;
            }
        }
        let mut staged = self.launch_config(host.store.clone())?;
        staged.conversation_store = host.conversation_store.clone();
        staged.memory_store = host.memory_store.clone();
        Ok(staged)
    }
    /// Prepare a fresh configuration for host-specific adapter and policy bindings.
    pub fn config<S: RunStore + StateStore + 'static>(
        &self,
        store: Arc<S>,
    ) -> Result<ApplicationConfig<'static, Arc<S>>> {
        let mut builder = self.builder_for_host().storage(store.clone());
        if self.storage_requirements().is_some_and(|caps| caps.memory) {
            builder = builder.memory(store);
        }
        self.install(builder.into_config()?)
    }
    pub fn host(&self) -> Result<Host<Arc<MemoryRunStore>>> {
        if self.storage_plan().is_some_and(|p| {
            p.require_durable
                || !p.adapters.contains(&crate::Adapter::Fixture)
                || p.roles.iter().any(|(_, id)| *id != p.id)
        }) {
            return Err(Error(
                "registered storage requires an explicit launch binding".into(),
            ));
        }
        let store = match self.storage_component() {
            Some(s) => s.build_offline()?,
            None => MemoryRunStore::default(),
        };
        Host::from_config(self.config(Arc::new(store))?)
    }
    /// Offline upgrade report. No deployment secrets, accounts or connection attempts.
    pub fn execution_report(&self) -> Result<serde_json::Value> {
        let config = self.config(Arc::new(MemoryRunStore::default()))?;
        let index = self
            .inspection_host()?
            .application()
            .composition_inventory()?;
        let plan = &config.runtime.selected.plan;
        let mut report = vec![];
        for route in &config.triggered_workflows {
            let manifest = plan.compile(&index, &route.workflow)?;
            let user = config
                .triggers
                .iter()
                .any(|(id, t)| id == &route.trigger && matches!(t, Trigger::UserMessage));
            let policy = plan
                .routes
                .get(&(route.trigger.clone(), route.target.clone()));
            let decision = match policy {
                None if manifest.needs.is_empty() => {
                    if user {
                        "verified user, no service access"
                    } else {
                        "legacy, no service access"
                    }
                }
                None => "policy required",
                Some(p)
                    if user != (p.mode == services::Mode::User)
                        || p.assignments(&manifest).is_err() =>
                {
                    "review incompatible policy"
                }
                Some(_) => "recheck deployment assignments",
            };
            report.push(serde_json::json!({"trigger":route.trigger,"workflow":route.workflow,"target":route.target,"decision":decision,"requirements":manifest.needs.len()}));
        }
        Ok(serde_json::json!(report))
    }
    /// Inspect requirements without accepting triggers or activating any accounts.
    pub fn service_manifest(&self, workflow: &str) -> Result<services::Manifest> {
        self.service_plan()?.compile(
            &self
                .inspection_host()?
                .application()
                .composition_inventory()?,
            workflow,
        )
    }
    /// Catalog validation uses a scratch store, never the registered factory.
    pub(super) fn inspection_host(&self) -> Result<Host<Arc<MemoryRunStore>>> {
        let mut config = self.config(Arc::new(MemoryRunStore::default()))?;
        config.runtime.selected.plan.routes.clear();
        config.runtime.selected.plan.access.clear();
        Host::from_config(config)
    }
}

/// The selected agent retains its actual model, tools and optional handler.
/// Bind to an installed host to preserve its state, policy and release.
pub struct SelectedAgent<'a> {
    project: &'a Project,
    built: &'a BuiltAgent,
}
impl SelectedAgent<'_> {
    pub fn definition(&self) -> &Agent {
        &self.built.agent
    }
    pub fn bind<'host, 'r, S: RunStore>(
        &self,
        host: &'host Application<'r, S>,
    ) -> Result<ComponentHandle<'host, 'r, S>> {
        if host.application_name() != self.project.id
            || !host.from_selection(&self.project.instance)
        {
            return Err(Error("agent unavailable in this project".into()));
        }
        host.agent(&self.built.agent.name)
    }
}
impl Project {
    pub fn agents(&self) -> impl Iterator<Item = SelectedAgent<'_>> {
        self.agents.iter().map(|built| SelectedAgent {
            project: self,
            built,
        })
    }
    pub fn agent(&self, id: &str) -> Result<SelectedAgent<'_>> {
        self.agents()
            .find(|a| a.built.agent.name == id)
            .ok_or_else(|| Error("agent unavailable".into()))
    }
    pub fn workflows(&self) -> impl Iterator<Item = &Graph> {
        self.declarations.values().filter_map(|d| match &d.value {
            Definition::Workflow(g) => Some(g),
            _ => None,
        })
    }
    pub fn workflow(&self, id: &str) -> Result<&Graph> {
        self.workflows()
            .find(|g| g.id == id)
            .ok_or_else(|| Error("workflow unavailable".into()))
    }
    pub fn tools(&self) -> impl Iterator<Item = &dyn Tool> {
        self.declarations.values().filter_map(|d| match &d.value {
            Definition::Tool(t) => Some(t.as_ref()),
            _ => None,
        })
    }
    pub fn tool(&self, id: &str) -> Result<&dyn Tool> {
        match self
            .declarations
            .get(&format!("tool/{id}"))
            .map(|d| &d.value)
        {
            Some(Definition::Tool(t)) => Ok(t.as_ref()),
            _ => Err(Error("tool unavailable".into())),
        }
    }
    pub fn step(&self, id: &str) -> Result<&dyn Tool> {
        self.extensions
            .steps
            .get(id)
            .map(AsRef::as_ref)
            .ok_or_else(|| Error("step body unavailable".into()))
    }
    pub fn mcp_servers(&self) -> impl Iterator<Item = &str> {
        self.extensions.servers.keys().map(String::as_str)
    }
    pub fn mcp_server(&self, id: &str) -> Result<selected::Server<'_>> {
        let (key, server) = self
            .extensions
            .servers
            .get_key_value(id)
            .ok_or_else(|| Error("server unavailable".into()))?;
        Ok(selected::Server::new(key, server.as_ref()))
    }
    fn selected(&self) -> Result<selected::Selected> {
        Ok(selected::Selected {
            plan: self.service_plan()?,
            instance: self.instance.clone(),
            prior_tools: Default::default(),
            bodies: self
                .extensions
                .steps
                .iter()
                .map(|(k, t)| (format!("step-definition/{k}"), t.clone()))
                .chain(
                    self.extensions
                        .functions
                        .iter()
                        .map(|(k, t)| (format!("function/{k}"), t.clone())),
                )
                .collect(),
            servers: self
                .extensions
                .servers
                .iter()
                .map(|(k, t)| (k.clone(), t.clone() as Arc<dyn agent360_core::McpServer>))
                .collect(),
        })
    }
}
