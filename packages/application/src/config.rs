use crate::{Agent, Application, ComponentKind};
use agent360_core::{
    ComponentCall, Error, Executor, Invocation, McpServer, Message, ModelProvider, ModelRequest,
    Result, Role, RunStore, StepHost, Tool, telemetry,
};
use agent360_runtime::graph::{Graph, GraphRun, run_graph};
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct RuntimeSettings {
    /// Permit authorized reply frame storage and output cursor access.
    pub resumable_streams: bool,
    pub selected: crate::selected::Selected,
    pub composition_budget: usize,
    pub authored: crate::inventory::Authored,
    /// Source-only development checkout or host-verified release selection.
    pub linked_sources: bool,
    pub local_source: Option<crate::LocalSource>,
    /// Non-secret environment binding version supplied by the deployment host.
    pub binding_revision: Option<String>,
    pub studio_controller: Option<Arc<dyn crate::releases::publication::StudioController>>,
    pub release_host: Option<Arc<dyn crate::releases::ReleaseHost>>,
    pub git_releases: Option<crate::GitReleases>,
    /// Authored budgets retained when a provider is built with a stricter limit.
    pub declared_call_limits: std::collections::BTreeMap<String, usize>,
    /// Operational limits can only reduce reviewed model budgets.
    pub call_ceilings: std::collections::BTreeMap<String, usize>,
    /// Verified storage capabilities at activation. No physical binding values.
    pub storage_durable: Option<bool>,
    /// Table declarations with a compatible schema bound during activation.
    pub ready_tables: std::collections::BTreeSet<String>,
    /// Optional, validated ownership index from the application build.
    pub project_sources: Option<crate::ProjectSources>,
    /// Root workflow wall-clock budget. None explicitly disables the default deadline.
    pub run_timeout_ms: Option<u64>,
    /// Project-owned component defaults, validated against registered contracts on startup.
    pub source_defaults: std::collections::BTreeMap<String, Value>,
    /// Opt in trusted test targets with example inputs. Only pure workflows are accepted.
    pub test_scenarios: std::collections::BTreeMap<String, crate::playground::Scenario>,
    pub studio_tests: std::collections::BTreeMap<String, Value>,
    /// Agent model key to its registered provider key, explicitly enabled for direct tests.
    pub studio_model_providers: std::collections::BTreeMap<String, String>,
    pub application: String,
    pub release: String,
    pub operators: std::collections::BTreeSet<String>,
}
impl Default for RuntimeSettings {
    fn default() -> Self {
        Self {
            selected: Default::default(),
            resumable_streams: true,
            composition_budget: 256,
            authored: Default::default(),
            linked_sources: false,
            local_source: None,
            binding_revision: None,
            studio_controller: None,
            release_host: None,
            git_releases: None,
            declared_call_limits: Default::default(),
            call_ceilings: Default::default(),
            project_sources: None,
            storage_durable: None,
            ready_tables: Default::default(),
            run_timeout_ms: Some(120_000),
            source_defaults: Default::default(),
            studio_tests: Default::default(),
            test_scenarios: Default::default(),
            studio_model_providers: Default::default(),
            application: "local".into(),
            release: "development".into(),
            operators: std::collections::BTreeSet::new(),
        }
    }
}
pub enum AgentRegistration<'a> {
    Handler {
        key: String,
        agent: Agent,
        executor: Box<dyn Executor + 'a>,
    },
    Borrowed {
        key: String,
        agent: Agent,
        provider: &'a dyn ModelProvider,
        tools: Vec<&'a dyn Tool>,
    },
    Owned {
        key: String,
        agent: Agent,
        provider: Arc<dyn ModelProvider>,
        tools: Vec<Arc<dyn Tool>>,
    },
}
impl AgentRegistration<'_> {
    pub fn key(&self) -> &str {
        match self {
            Self::Handler { key, .. } | Self::Owned { key, .. } | Self::Borrowed { key, .. } => key,
        }
    }
    pub fn agent(&self) -> &Agent {
        match self {
            Self::Handler { agent, .. }
            | Self::Owned { agent, .. }
            | Self::Borrowed { agent, .. } => agent,
        }
    }
    pub fn agent_mut(&mut self) -> &mut Agent {
        match self {
            Self::Handler { agent, .. }
            | Self::Owned { agent, .. }
            | Self::Borrowed { agent, .. } => agent,
        }
    }
}
pub struct ApplicationConfig<'a, S> {
    pub store: S,
    /// Additional restrictions on verified caller operations. Existing ownership checks still apply.
    pub authorizer: Option<Arc<dyn crate::Authorizer>>,
    pub runtime: RuntimeSettings,
    pub agents: Vec<AgentRegistration<'a>>,
    pub workflows: Vec<(String, Graph)>,
    /// Explicit compiled definitions for checkpoints and receipts of a prior release.
    pub recovery: Vec<(String, Graph)>,
    /// Generation-only variants of retired chat releases.
    pub retired_generation: Vec<(String, Graph)>,
    /// Direct SDK delivery bindings. These never create a project workflow.
    pub notification_webhooks: Vec<crate::messaging::NotificationWebhook>,
    /// Optional non-chat entry points for workflows that also serve CLI or webhooks.
    pub generation_only: Vec<Graph>,
    pub private_reply_policy: Option<crate::messaging::SharedPolicy>,
    pub tools: Vec<(String, Arc<dyn Tool>)>,
    pub providers: Vec<(String, Arc<dyn ModelProvider>)>,
    pub notification_sinks: Vec<(String, crate::NotificationRoute)>,
    pub delivery_sinks: Vec<(String, Arc<dyn agent360_core::DeliverySink>)>,
    pub mcp_servers: Vec<(String, Arc<dyn McpServer>)>,
    pub executors: Vec<(String, Box<dyn Executor + 'a>)>,
    pub surfaces: Vec<(String, crate::ChatSurface)>,
    pub triggers: Vec<(String, crate::Trigger)>,
    pub triggered_workflows: Vec<crate::TriggeredWorkflow>,
    pub conversation_store: Option<Arc<dyn agent360_core::StateStore>>,
    pub memory_store: Option<Arc<dyn agent360_core::StateStore>>,
}
impl<'a, S> ApplicationConfig<'a, S> {
    pub fn new(store: S) -> Self {
        Self {
            store,
            authorizer: None,
            runtime: RuntimeSettings::default(),
            agents: vec![],
            workflows: vec![],
            recovery: vec![],
            retired_generation: vec![],
            notification_webhooks: vec![],
            generation_only: vec![],
            private_reply_policy: None,
            tools: vec![],
            providers: vec![],
            mcp_servers: vec![],
            delivery_sinks: vec![],
            notification_sinks: vec![],
            executors: vec![],
            surfaces: vec![],
            triggers: vec![],
            triggered_workflows: vec![],
            conversation_store: None,
            memory_store: None,
        }
    }

    /// Register the conventional user-message triggered workflow for an agent.
    /// A named trigger registered by the host still takes precedence.
    pub fn register_agent_message_workflow(
        &mut self,
        agent: impl Into<String>,
        workflow: impl Into<String>,
    ) {
        let trigger = crate::constants::DEFAULT_USER_MESSAGE_TRIGGER;
        if !self.triggers.iter().any(|(key, _)| key == trigger) {
            self.triggers
                .push((trigger.into(), crate::Trigger::UserMessage));
        }
        let agent = agent.into();
        self.triggered_workflows.push(crate::TriggeredWorkflow {
            trigger: trigger.into(),
            target: Some(agent),
            workflow: workflow.into(),
            translate: Ok,
        });
    }
}
struct Boxed<'a>(Box<dyn Executor + 'a>);
impl Executor for Boxed<'_> {
    fn execute_in(
        &self,
        input: &str,
        context: &Invocation,
        host: Option<&dyn StepHost>,
    ) -> agent360_core::ExecutionReport {
        self.0.execute_in(input, context, host)
    }
    fn tool_contracts(&self) -> Vec<(agent360_core::ToolDefinition, Option<serde_json::Value>)> {
        self.0.tool_contracts()
    }
    fn tool_definitions(&self) -> Vec<agent360_core::ToolDefinition> {
        self.0.tool_definitions()
    }
    fn execute_with_context(&self, input: &str, context: &Invocation) -> Result<String> {
        self.0.execute_with_context(input, context)
    }
    fn execute_report(&self, input: &str, context: &Invocation) -> agent360_core::ExecutionReport {
        self.0.execute_report(input, context)
    }
    fn execute(&self, input: &str) -> Result<String> {
        self.0.execute(input)
    }
}
fn insert<T>(map: &mut std::collections::BTreeMap<String, T>, key: String, value: T) -> Result<()> {
    if key.trim().is_empty() || map.contains_key(&key) {
        return Err(Error("blank or duplicate registration key".into()));
    }
    map.insert(key, value);
    Ok(())
}
impl<'a, S: RunStore> Application<'a, S> {
    pub fn from_config(config: ApplicationConfig<'a, S>) -> Result<Self> {
        Self::from_config_in(config, Default::default())
    }
    pub fn from_config_in(
        config: ApplicationConfig<'a, S>,
        workspace: crate::Workspace,
    ) -> Result<Self> {
        if let Some(error) = config.validate_manifest().into_iter().next() {
            return Err(error);
        }
        let mut app = Self::new(config.store);
        app.workspace = workspace;
        app.authorizer = config.authorizer;
        app.configure(config.runtime)?;
        for agent in config.agents {
            match agent {
                AgentRegistration::Handler {
                    key,
                    agent,
                    executor,
                } => app.register_handler_agent(key, agent, Boxed(executor))?,
                AgentRegistration::Borrowed {
                    key,
                    agent,
                    provider,
                    tools,
                } => app.register_agent(key, agent, provider, tools)?,
                AgentRegistration::Owned {
                    key,
                    agent,
                    provider,
                    tools,
                } => app.register_owned_agent(key, agent, provider, tools)?,
            }
        }
        for (key, value) in config.executors {
            app.register_executor(key, Boxed(value))?;
        }
        for (key, value) in config.tools {
            app.register_tool(key, value)?;
        }
        for (key, value) in config.providers {
            app.register_provider(key, value)?;
        }
        for (key, value) in config.delivery_sinks {
            app.register_delivery_sink(key, value)?;
        }
        for (key, value) in config.mcp_servers {
            app.register_mcp_server(key, value)?;
        }
        for (key, value) in config.workflows {
            app.register_workflow(key, value)?;
        }
        app.private_policy = config.private_reply_policy;
        for (release, graph) in config.recovery {
            if release.trim().is_empty()
                || release == app.settings.release
                || app
                    .recovery
                    .insert((release, graph.id.clone()), graph)
                    .is_some()
            {
                return Err(Error("invalid recovery workflow registration".into()));
            }
        }
        for (release, graph) in config.retired_generation {
            let key = (release, graph.id.clone());
            if !app.recovery.contains_key(&key)
                || app.retired_generation.insert(key, graph).is_some()
            {
                return Err(Error("invalid retired generation workflow".into()));
            }
        }
        for graph in config.generation_only {
            let active = app.workflow(&graph.id)?;
            if crate::messaging::reply_kind(active).is_none()
                || graph
                    .nodes
                    .values()
                    .any(|n| crate::messaging::builtin(n).is_some())
                || graph.version == active.version
                || app
                    .generation_only
                    .insert(graph.id.clone(), graph)
                    .is_some()
            {
                return Err(Error("invalid non-chat entry point".into()));
            }
        }
        for (key, surface) in config.surfaces {
            app.register_surface(key, surface)?;
        }
        for (key, trigger) in config.triggers {
            app.register_trigger(key, trigger)?;
        }
        for triggered_workflow in config.triggered_workflows {
            app.register_triggered_workflow(triggered_workflow)?;
        }
        app.conversations = config.conversation_store;
        app.memory = config.memory_store;
        for (key, route) in config.notification_sinks {
            app.register_notification_sink(key, route)?;
        }
        app.install_delivery_children()?;
        for hook in config.notification_webhooks {
            app.bind_notification_webhook(hook)?;
        }
        app.validate()?;
        app.reconcile_catalog()?;
        app.initialize_release()?;
        app.index_graphs()?;
        app.persist_triggered_workflows()?;
        if !app.settings.authored.definitions.is_empty() {
            app.composition_pin = Some(app.composition_inventory()?.snapshot_id()?);
        }
        if !app.settings.selected.plan.services.definitions.is_empty()
            || !app.settings.selected.plan.routes.is_empty()
        {
            app.service_activate()?;
            app.service_directory()?
                .project(&app.settings.selected.plan.services)?;
        }
        app.retain_inventory()?;
        Ok(app)
    }
    /// Operator-visible startup evidence. It is not a live database probe.
    pub fn storage_readiness(&self) -> Option<Value> {
        self.settings.storage_durable.map(|durable|serde_json::json!({"durable":durable,"ready_tables":self.settings.ready_tables}))
    }
    pub fn configure(&mut self, mut settings: RuntimeSettings) -> Result<()> {
        if self.serving.is_some() {
            return Err(crate::git::drift());
        }
        if settings.application.trim().is_empty() || settings.release.trim().is_empty() {
            return Err(Error("application/release must not be blank".into()));
        }
        // Preserve existing local keys. Reserve the prefix so a default workspace
        // cannot impersonate the serialized identity of a hosted deployment.
        const PREFIX: &str = "agent360-workspace:";
        if settings.application.starts_with(PREFIX) {
            return Err(Error("reserved application namespace".into()));
        }
        if self.workspace != crate::Workspace::default() {
            let scope = self.workspace.scope(&settings.application)?;
            self.display_application = Some(settings.application);
            settings.application = format!("{PREFIX}{scope}");
        }
        self.settings = settings;
        Ok(())
    }
    pub fn register_tool(&mut self, key: impl Into<String>, tool: Arc<dyn Tool>) -> Result<()> {
        let key = key.into();
        if self.tools.contains_key(&key) {
            return Err(Error("blank or duplicate registration key".into()));
        }
        self.install_tools([(
            key.clone(),
            crate::registry::ToolContract {
                input: tool.definition().input_schema,
                output: tool.output_schema(),
            },
        )])?;
        self.tools.insert(key, tool);
        Ok(())
    }
    pub fn register_provider(
        &mut self,
        key: impl Into<String>,
        provider: Arc<dyn ModelProvider>,
    ) -> Result<()> {
        insert(&mut self.providers, key.into(), provider)
    }
    pub fn register_mcp_server(
        &mut self,
        key: impl Into<String>,
        server: Arc<dyn McpServer>,
    ) -> Result<()> {
        let definitions = server.tools()?;
        let mut names = std::collections::BTreeSet::new();
        if definitions
            .iter()
            .any(|d| d.name.trim().is_empty() || !names.insert(&d.name))
        {
            return Err(Error("invalid MCP tool inventory".into()));
        }
        insert(&mut self.mcp, key.into(), server)
    }
    pub fn mcp_servers(&self) -> Vec<&str> {
        self.mcp
            .keys()
            .chain(self.settings.selected.servers.keys())
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn register_workflow(&mut self, key: impl Into<String>, graph: Graph) -> Result<()> {
        graph.validate()?;
        crate::messaging::validate(&graph)?;
        let key = key.into();
        if graph.id != key || self.sdk_plans.contains_key(&key) {
            return Err(Error("workflow key must match stable graph ID".into()));
        }
        if self.components().iter().any(|c| c.key == key) {
            return Err(Error("component already registered".into()));
        }
        insert(&mut self.workflows, key, Arc::new(graph))
    }
    pub fn workflow(&self, key: &str) -> Result<&Graph> {
        self.workflows
            .get(key)
            .map(Arc::as_ref)
            .ok_or_else(|| Error("workflow not found".into()))
    }
    pub(crate) fn workflow_at(&self, key: &str, release: &str, chat: bool) -> Result<&Graph> {
        if release != self.settings.release {
            if !chat && let Some(graph) = self.retired_generation.get(&(release.into(), key.into()))
            {
                return Ok(graph);
            }
            return self
                .recovery
                .get(&(release.into(), key.into()))
                .ok_or_else(|| {
                    Error("incompatible workflow/release/input/caller for resume".into())
                });
        }
        if !chat && let Some(graph) = self.generation_only.get(key) {
            return Ok(graph);
        }
        if let Some(graph) = self.sdk_plans.get(key) {
            return Ok(graph);
        }
        self.workflow(key)
    }
    /// Only persisted checkpoints and their children can select a retired release.
    pub(crate) fn execution_release(&self, id: &str, context: &Invocation) -> Result<String> {
        if !self.recovery.is_empty() {
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("checkpoint capability unavailable".into()))?;
            if let Some(saved) =
                store.load(&format!("execution:{}", self.settings.application), id)?
            {
                return saved.value["release"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| Error("invalid checkpoint release".into()));
            }
            if let Some(parent) = &context.parent_run {
                let run = self.graph_run(parent)?;
                if run.context.caller != context.caller {
                    return Err(Error("parent caller mismatch".into()));
                }
                return Ok(run.release);
            }
        }
        Ok(self.settings.release.clone())
    }
    pub fn tool(&self, key: &str) -> Result<&dyn Tool> {
        self.tools
            .get(key)
            .map(Arc::as_ref)
            .ok_or_else(|| Error("tool not found".into()))
    }
    pub fn validate(&self) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::CONFIGURATION, || {
            if self.settings.application.trim().is_empty()
                || self.settings.release.trim().is_empty()
            {
                return Err(Error("invalid runtime settings".into()));
            }
            let active = self
                .workflows
                .values()
                .map(Arc::as_ref)
                .chain(self.generation_only.values())
                .chain(self.sdk_plans.values());
            let retired = self.recovery.iter().chain(self.retired_generation.iter());
            for (release, graph) in active
                .map(|g| (self.settings.release.as_str(), g))
                .chain(retired.map(|((r, _), g)| (r.as_str(), g)))
            {
                crate::messaging::validate(graph)?;
                graph.validate()?;
                for node in graph.nodes.values() {
                    if let Some(task) = crate::messaging::builtin(node)
                        && let Some(child) = &task.keyed_child
                    {
                        let graph = self.workflow_at(child, release, false)?;
                        if graph.nodes.len() != 1
                            || !graph
                                .nodes
                                .values()
                                .next()
                                .and_then(crate::messaging::builtin)
                                .is_some_and(|t| {
                                    t.kind == crate::messaging::Kind::Notify
                                        && t.delivery_input
                                        && t.sink == task.sink
                                })
                        {
                            return Err(Error(
                                "expected matching SDK Notify child workflow".into(),
                            ));
                        }
                    }
                    for call in node.task.references() {
                        self.validate_call(&call, release)?;
                        if let Some(binding) = node.task.binding() {
                            self.validate_binding(&call, binding, release)?
                        }
                    }
                }
            }
            for tool in self.tools.values() {
                for call in tool.references() {
                    self.validate_call(&call, &self.settings.release)?;
                    if let Some(binding) = tool.binding() {
                        self.validate_binding(&call, binding, &self.settings.release)?
                    }
                }
            }
            self.validate_dispatch()?;
            Ok(())
        })
    }
    pub(crate) fn validate_call(&self, call: &ComponentCall, release: &str) -> Result<()> {
        let valid = match call {
            ComponentCall::Agent { key } => self
                .components()
                .iter()
                .any(|c| c.key == key && c.kind == ComponentKind::Agent),
            ComponentCall::Tool { key } => {
                self.tools.contains_key(key)
                    || self.settings.selected.bodies.contains_key(key)
                    || (release != self.settings.release
                        && self
                            .settings
                            .selected
                            .prior_tools
                            .contains_key(&(release.to_owned(), key.clone())))
            }
            ComponentCall::Workflow { key } => {
                !self.sdk_plans.contains_key(key) && self.workflow_at(key, release, false).is_ok()
            }
            ComponentCall::FanOut { workflow, options } => {
                options.validate().is_ok() && self.workflow_at(workflow, release, false).is_ok()
            }
            ComponentCall::Delivery { sink } => self.delivery_sinks.contains_key(sink),
            ComponentCall::NotificationBatch { sink } => {
                self.notification_routes.contains_key(sink)
            }
            ComponentCall::Model { provider, .. } => self.providers.contains_key(provider),
            ComponentCall::Delegate { parent, target } => {
                self.get(parent).is_ok()
                    && self.get(target).is_ok()
                    && self
                        .policy(parent)
                        .is_some_and(|p| p.allowed_subagents.contains(target))
            }
            ComponentCall::Remember { agent } => {
                self.memory.is_some() && self.policy(agent).is_some_and(|p| p.long_term.is_some())
            }
            ComponentCall::ConnectedApp { app, operation } => self
                .settings
                .selected
                .plan
                .services
                .get(&format!("connected-app/{app}"))?
                .contracts
                .contains_key(operation),
            ComponentCall::Mcp { server, tool } => self
                .mcp_server(server)
                .is_ok_and(|s| s.operation(tool).is_ok()),
        };
        if valid {
            Ok(())
        } else {
            Err(Error("unresolved graph component reference".into()))
        }
    }
    pub fn run_workflow(
        &self,
        key: &str,
        id: &str,
        input: Value,
        context: Invocation,
    ) -> Result<GraphRun> {
        let release = self.execution_release(id, &context)?;
        if !self.workflows.contains_key(key) && self.graph_run(id).is_err() {
            return Err(Error(
                "internal execution requires a durable binding".into(),
            ));
        }
        self.run_workflow_at(key, id, input, context, &release)
    }
    pub(crate) fn run_workflow_at(
        &self,
        key: &str,
        id: &str,
        input: Value,
        mut context: Invocation,
        release: &str,
    ) -> Result<GraphRun> {
        self.validate()?;
        self.prepare_control(id, &mut context)?;
        if context.workflow_stack.contains(&key.to_owned())
            || context.workflow_stack.len() >= crate::constants::MAX_DELEGATION_DEPTH
        {
            return Err(Error("nested workflow cycle/depth limit".into()));
        }
        self.bind_graph(key, &mut context);
        context.workflow_stack.push(key.into());
        context.durable = true;
        context.application = self.settings.application.clone();
        context.run_id = id.into();
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("store does not support workflow checkpoints".into()))?;
        let root = context.control_root.clone().unwrap_or_else(|| id.into());
        let workflow = self.workflow_at(key, release, context.explicit_reply)?;
        let configured = self.execution_graph(workflow, &context)?;
        let workflow = configured.as_ref();
        if context.explicit_reply && crate::messaging::reply_kind(workflow).is_some() {
            self.verify_origin(&context, context.shared_reply)?;
        }
        {
            let mut controls = self
                .controls
                .lock()
                .map_err(|_| Error("run control lock poisoned".into()))?;
            let entry = controls
                .entry(root.clone())
                .or_insert_with(|| (context.control.clone().unwrap_or_default(), 0));
            entry.1 += 1;
            context.control = Some(entry.0.clone());
        }
        let result = run_graph(workflow, store, self, release, id, input, context);
        let mut controls = self
            .controls
            .lock()
            .map_err(|_| Error("run control lock poisoned".into()))?;
        if let Some(entry) = controls.get_mut(&root) {
            entry.1 -= 1;
            if entry.1 == 0 {
                controls.remove(&root);
            }
        }
        drop(controls);
        if let Ok(run) = &result {
            self.finalize_facts(run)?;
        }
        result
    }
    pub fn execute_workflow(
        &self,
        key: &str,
        input: Value,
        mut context: Invocation,
    ) -> Result<GraphRun> {
        self.validate()?;
        self.workflow(key)?;
        self.prepare_control("", &mut context)?;
        if context.workflow_stack.contains(&key.to_owned())
            || context.workflow_stack.len() >= crate::constants::MAX_DELEGATION_DEPTH
        {
            return Err(Error("nested workflow cycle/depth limit".into()));
        }
        self.bind_graph(key, &mut context);
        context.workflow_stack.push(key.into());
        context.application = self.settings.application.clone();
        context.durable = false;
        agent360_runtime::graph::execute_graph(
            &*self.execution_graph(
                self.workflow_at(key, &self.settings.release, context.explicit_reply)?,
                &context,
            )?,
            self,
            input,
            context,
        )
    }
    pub fn enqueue_workflow(
        &self,
        key: &str,
        id: &str,
        input: Value,
        context: Invocation,
    ) -> Result<GraphRun> {
        let release = self.execution_release(id, &context)?;
        self.workflow(key)?;
        self.enqueue_workflow_at(key, id, input, context, &release)
    }
    pub(crate) fn enqueue_workflow_at(
        &self,
        key: &str,
        id: &str,
        input: Value,
        mut context: Invocation,
        release: &str,
    ) -> Result<GraphRun> {
        self.validate()?;
        self.prepare_control(id, &mut context)?;
        if context.workflow_stack.contains(&key.to_owned())
            || context.workflow_stack.len() >= crate::constants::MAX_DELEGATION_DEPTH
        {
            return Err(Error("nested workflow cycle/depth limit".into()));
        }
        self.bind_graph(key, &mut context);
        context.workflow_stack.push(key.into());
        context.application = self.settings.application.clone();
        context.run_id = id.into();
        context.durable = true;
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("checkpoint capability unavailable".into()))?;
        agent360_runtime::graph::enqueue_graph(
            &*self.execution_graph(
                self.workflow_at(key, release, context.explicit_reply)?,
                &context,
            )?,
            store,
            release,
            id,
            input,
            context,
        )
    }
    /// Recheck the original decision before continuing on behalf of a reviewer.
    pub fn resume_decision(
        &self,
        id: &str,
        step: &str,
        caller: &crate::VerifiedCaller,
    ) -> Result<GraphRun> {
        let run = self.graph_run(id)?;
        let approval = run
            .steps
            .get(step)
            .and_then(|s| s.approval.as_ref())
            .filter(|a| a.reviewer == caller.id() && a.decision.is_some())
            .ok_or_else(|| Error("approval unavailable".into()))?;
        if approval.decided_by.as_deref() != Some(self.ensure_user(caller)?.user_id.as_str()) {
            return Err(Error("approval unavailable".into()));
        }
        self.continue_workflow(id, Some(caller))
    }

    /// Resume accepted trusted work and then any waiting parent graph using stored context.
    pub fn resume_workflow(&self, id: &str) -> Result<GraphRun> {
        self.continue_workflow(id, None)
    }
    fn continue_workflow(
        &self,
        id: &str,
        reviewer: Option<&crate::VerifiedCaller>,
    ) -> Result<GraphRun> {
        let mut current = id.to_owned();
        for _ in 0..crate::constants::MAX_DELEGATION_DEPTH {
            let run = self.graph_run(&current)?;
            let parent = run.context.parent_run.clone();
            let mut context = run.context;
            if context.workflow_stack.last() == Some(&run.workflow) {
                context.workflow_stack.pop();
            }
            if let Some(caller) = reviewer {
                self.authorize(caller, crate::Operation::ResumeRun(current.clone()))?;
            }
            let resumed = self.run_workflow(&run.workflow, &run.id, run.input, context)?;
            if matches!(
                resumed.status,
                agent360_core::RunStatus::Succeeded | agent360_core::RunStatus::Cancelled
            ) && let Some(parent) = parent
            {
                current = parent;
                continue;
            }
            return Ok(resumed);
        }
        Err(Error("parent workflow recovery depth exceeded".into()))
    }
    pub fn resume_pending(&self) -> Result<Vec<GraphRun>> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("checkpoint capability unavailable".into()))?;
        self.recover_notification_history()?;
        let mut results = self.recover_fanouts()?;
        if self.settings.selected.plan.deployment.connect.is_some() {
            results.extend(self.recover_connections()?);
        }
        for (id, state) in store.list(&format!("execution:{}", self.settings.application))? {
            let run: GraphRun =
                serde_json::from_value(state.value).map_err(|e| Error(e.to_string()))?;
            if run.context.release_pin.as_ref() != self.serving_release()
                || self.root_active(&run)?
                || self.is_fanout_child(&run)?
            {
                continue;
            }
            if self.ready_for_recovery(&run)? {
                results.push(self.resume_workflow(&id)?);
            }
            if results.len() >= crate::constants::MAX_RECOVERY_BATCH {
                break;
            }
        }
        Ok(results)
    }
    /// Internal adapter correlation only. Never trust transport-supplied identifiers here.
    pub fn run_trace_context(&self, id: &str) -> Option<agent360_core::telemetry::TraceContext> {
        use agent360_core::telemetry;
        let key = telemetry::propagation_key(&self.settings.application, id);
        let saved = self
            .runtime
            .store()
            .state_store()?
            .load(telemetry::TRACE_SCOPE, &key)
            .ok()??;
        let ctx: telemetry::TraceContext = serde_json::from_value(saved.value).ok()?;
        telemetry::TraceContext::parse(&ctx.header())
    }

    pub fn graph_run(&self, id: &str) -> Result<GraphRun> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("state capability unavailable".into()))?;
        let saved = store
            .load(&format!("execution:{}", self.settings.application), id)?
            .ok_or_else(|| Error("workflow run not found".into()))?;
        serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))
    }
    pub fn reconcile_effect(
        &self,
        id: &str,
        step: &str,
        expected_action: Value,
        output: Value,
        operator: &crate::VerifiedCaller,
    ) -> Result<()> {
        if !self.settings.operators.contains(operator.id()) {
            return Err(Error(
                "operator is not authorized to reconcile effects".into(),
            ));
        }
        self.authorize(
            operator,
            crate::Operation::ReconcileEffect {
                run: id.into(),
                step: step.into(),
            },
        )?;
        let user = self.ensure_user(operator)?;
        let run = self.graph_run(id)?;
        self.check_saved_release(&run)?;
        if self
            .workflow_at(&run.workflow, &run.release, run.context.explicit_reply)?
            .version
            != run.version
        {
            return Err(Error("reconciliation release mismatch".into()));
        }
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("state capability unavailable".into()))?;
        if let Some(record) = run.steps.get(step) {
            self.validate_step(
                &run.workflow,
                &record.node,
                "output_schema",
                &output,
                &run.context,
            )?;
        }
        agent360_runtime::graph::reconcile(
            self.workflow_at(&run.workflow, &run.release, run.context.explicit_reply)?,
            store,
            agent360_runtime::graph::ReconcileAction {
                application: &self.settings.application,
                run_id: id,
                step,
                operator: &user.user_id,
                expected_action,
                output,
            },
        )
    }
    pub fn decide(
        &self,
        id: &str,
        step: &str,
        verified_reviewer: &crate::VerifiedCaller,
        allow: bool,
    ) -> Result<()> {
        self.decide_checked(id, step, verified_reviewer, allow, None)
    }
    pub(crate) fn decide_checked(
        &self,
        id: &str,
        step: &str,
        verified_reviewer: &crate::VerifiedCaller,
        allow: bool,
        revision: Option<u64>,
    ) -> Result<()> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("state capability unavailable".into()))?;
        self.authorize(
            verified_reviewer,
            crate::Operation::Decide {
                run: id.into(),
                step: step.into(),
                allow,
            },
        )?;
        // A saved decision makes the run eligible for background recovery.
        self.authorize(verified_reviewer, crate::Operation::ResumeRun(id.into()))?;
        self.check_saved_release(&self.graph_run(id)?)?;
        let user = self.ensure_user(verified_reviewer)?;
        agent360_runtime::graph::decide_checked(
            store,
            &self.settings.application,
            id,
            step,
            verified_reviewer.id(),
            Some(&user.user_id),
            (allow, revision),
        )
    }
}
impl<S: RunStore> StepHost for Application<'_, S> {
    fn check_run_control(&self, ctx: &Invocation) -> Result<()> {
        ctx.check_control()?;
        if let Some(root) = ctx.control_root.as_deref().filter(|id| !id.is_empty())
            && let Some(store) = self.runtime.store().state_store()
            && store
                .load(
                    &format!("run_cancellation:{}", self.settings.application),
                    root,
                )?
                .is_some()
        {
            if let Some(control) = &ctx.control {
                control.cancel();
            }
            return Err(agent360_core::StopReason::Cancelled.error());
        }
        Ok(())
    }
    fn allows_fact_tool(&self, ctx: &Invocation, agent: &str, tool: &str) -> bool {
        self.check_fact_tool(ctx, agent, tool, None).is_ok()
    }
    fn invoke_fact_tool(&self, ctx: &Invocation, req: &crate::ToolRequest) -> Result<Value> {
        self.handle_fact_tool(ctx, req)
    }
    fn pin_review(&self, ctx: &Invocation, input: &Value) -> Result<()> {
        self.reviewed_result(ctx, input, true).map(drop)
    }
    fn review_result(&self, ctx: &Invocation, input: &Value) -> Result<Value> {
        self.reviewed_result(ctx, input, false)
    }
    fn record_use(&self, ctx: &Invocation, target: &ComponentCall) -> Result<()> {
        self.record_composed_call(ctx, target)
    }
    fn read_skill(&self, ctx: &Invocation, id: &str, resource: Option<&str>) -> Result<String> {
        self.read_skill_resource(ctx, id, resource)
    }
    fn services_ready(&self, ctx: &Invocation) -> Result<bool> {
        self.service_ready(ctx)
    }
    fn reserve_call(&self, ctx: &Invocation, target: &ComponentCall) -> Result<()> {
        ctx.check_control()?;
        let limit = self.settings.composition_budget.min(4096);
        if !ctx.durable {
            return ctx
                .control
                .as_ref()
                .ok_or_else(|| Error("missing execution control".into()))?
                .charge(limit);
        }
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("missing composition budget".into()))?;
        let scope = serde_json::json!([
            "composition-budget",
            self.application_key(),
            ctx.control_root.as_ref().unwrap_or(&ctx.run_id)
        ])
        .to_string();
        let call = crate::git::digest(&(&ctx.run_id, &ctx.step_id, &ctx.placement_path, target))?;
        for _ in 0..32 {
            let saved = store.load(&scope, "calls")?;
            let rev = saved.as_ref().map(|s| s.revision);
            let mut seen: std::collections::BTreeSet<String> = match saved {
                Some(v) => serde_json::from_value(v.value)
                    .map_err(|_| Error("invalid call budget".into()))?,
                None => Default::default(),
            };
            if seen.contains(&call) {
                return Ok(());
            }
            if seen.len() >= limit {
                return Err(Error("composition call budget exhausted".into()));
            }
            seen.insert(call.clone());
            if store
                .compare_exchange(&scope, "calls", rev, serde_json::json!(seen))
                .is_ok()
            {
                return Ok(());
            }
        }
        Err(Error("composition budget conflict".into()))
    }
    fn pin_program(
        &self,
        ctx: &Invocation,
        request: &crate::ToolRequest,
        digest: &str,
    ) -> Result<()> {
        let conflict = || Error("incompatible program continuation".into());
        let store = self
            .runtime
            .store()
            .state_store()
            .filter(|s| s.capabilities().persistent)
            .ok_or_else(conflict)?;
        let scope = serde_json::json!([
            "program.v1",
            self.application_key(),
            ctx.run_id,
            ctx.step_id,
            ctx.placement_path
        ])
        .to_string();
        let id = crate::git::digest(&(&request.agent, &request.call.id))?;
        let pin = serde_json::json!([
            digest,
            ctx.release_pin,
            ctx.composition_revision,
            ctx.caller,
            ctx.user_id
        ]);
        if let Some(row) = store.load(&scope, &id)? {
            if row.value != pin {
                return Err(conflict());
            }
        } else {
            store.compare_exchange(&scope, &id, None, pin)?;
        }
        Ok(())
    }
    fn tool_answer(
        &self,
        ctx: &Invocation,
        request: &crate::ToolRequest,
        prompt: &str,
        schema: &Value,
        approval: bool,
    ) -> Result<Value> {
        self.request_tool_input(ctx, request, prompt, schema, approval)
    }
    fn tool_plan(
        &self,
        ctx: &Invocation,
        id: &str,
        write: Option<&agent360_core::ModelResponse>,
    ) -> Result<Option<agent360_core::ModelResponse>> {
        Ok(self
            .metered_tool_plan(ctx, id, write.map(|p| (p, 1)))?
            .map(|(p, _)| p))
    }
    fn metered_tool_plan(
        &self,
        ctx: &Invocation,
        id: &str,
        write: Option<(&agent360_core::ModelResponse, usize)>,
    ) -> Result<Option<(agent360_core::ModelResponse, usize)>> {
        if !ctx.durable {
            return Ok(None);
        }
        let denied = || Error("agent proposal conflict".into());
        let store = self.runtime.store().state_store().ok_or_else(denied)?;
        let scope = serde_json::json!([
            "tool-plan.v1",
            self.application_key(),
            ctx.run_id,
            ctx.step_id,
            ctx.placement_path
        ])
        .to_string();
        if let Some((plan, attempts)) = write {
            let mut value = serde_json::to_value(plan).map_err(|_| denied())?;
            value["_agent360_attempts"] = serde_json::json!(attempts);
            if value.to_string().len() > 131072 {
                return Err(denied());
            }
            store.compare_exchange(&scope, id, None, value)?;
            return Ok(None);
        }
        store
            .load(&scope, id)?
            .map(|mut r| {
                let attempts = match r
                    .value
                    .as_object_mut()
                    .ok_or_else(denied)?
                    .remove("_agent360_attempts")
                {
                    Some(n) => n
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .filter(|n| *n > 0)
                        .ok_or_else(denied)?,
                    None => 1,
                };
                Ok((
                    serde_json::from_value(r.value).map_err(|_| denied())?,
                    attempts,
                ))
            })
            .transpose()
    }
    fn tool_result(
        &self,
        ctx: &Invocation,
        request: &crate::ToolRequest,
        write: Option<&Value>,
    ) -> Result<Option<Value>> {
        let blocked = || Error("invalid tool receipt".into());
        if !ctx.durable
            || ctx.model_attempt.is_none()
            || ctx.run_id.is_empty()
            || ctx.step_id.is_empty()
        {
            return Err(blocked());
        }
        let store = self.runtime.store().state_store().ok_or_else(blocked)?;
        let scope = serde_json::json!([
            "call-agent-receipts.v1",
            self.application_key(),
            ctx.run_id,
            ctx.step_id,
            ctx.placement_path
        ])
        .to_string();
        let id = crate::git::digest(&(&request.agent, &request.call.id))?;
        let binding = crate::git::digest(&(
            self.execution_release(&ctx.run_id, ctx)?,
            &ctx.release_pin,
            &ctx.composition_revision,
            &ctx.service_revision,
            &ctx.config_generation,
            &ctx.caller,
            &ctx.user_id,
            &ctx.conversation,
            &request.call.name,
            &request.call.arguments,
        ))?;
        if let Some(value) = write {
            let receipt = serde_json::json!({"binding":binding,"output":value});
            if receipt.to_string().len() > 131072 {
                return Err(blocked());
            }
            store.compare_exchange(&scope, &id, None, receipt)?;
            return Ok(None);
        }
        let Some(row) = store.load(&scope, &id)? else {
            return Ok(None);
        };
        if row.value["binding"] != binding {
            return Err(blocked());
        }
        Ok(Some(row.value.get("output").ok_or_else(blocked)?.clone()))
    }
    fn prior_tool(&self, ctx: &Invocation, name: &str) -> Result<Option<&dyn Tool>> {
        if !ctx.durable || self.settings.selected.prior_tools.is_empty() {
            return Ok(None);
        }
        let release = self.execution_release(&ctx.run_id, ctx)?;
        if release == self.settings.release {
            return Ok(None);
        }
        Ok(self
            .settings
            .selected
            .prior_tools
            .get(&(release, name.into()))
            .map(AsRef::as_ref))
    }
    fn reply_capability(&self, ctx: &Invocation, shared: bool) -> Result<bool> {
        self.verify_origin(ctx, shared)
    }
    fn reply_frame(&self, ctx: &Invocation, shared: bool, frame: Value) -> Result<()> {
        self.check_run_control(ctx)?;
        self.push_frame(ctx, shared, frame)
    }
    fn finish_reply(&self, ctx: &Invocation, shared: bool, view: Value) -> Result<Value> {
        self.check_run_control(ctx)?;
        self.render_reply(ctx, shared, view)
    }

    fn step_parameters(
        &self,
        workflow: &str,
        node: &str,
        context: &Invocation,
        mut limits: std::collections::BTreeMap<String, u64>,
    ) -> Result<std::collections::BTreeMap<String, u64>> {
        if !limits.is_empty()
            && let Some(generation) = context.config_generation
        {
            let snapshot = self.snapshot(Some(generation))?;
            let key = format!("step/{}", serde_json::json!([workflow, node]));
            let invalid = || Error("incompatible step parameters".into());
            let step = snapshot.components.get(&key).ok_or_else(invalid)?;
            for (name, max) in &mut limits {
                *max = step.config[format!("parameter_{name}")]
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= *max)
                    .ok_or_else(invalid)?;
            }
        }
        Ok(limits)
    }
    fn validate_step(
        &self,
        workflow: &str,
        node: &str,
        field: &str,
        value: &Value,
        context: &Invocation,
    ) -> Result<()> {
        if let Some(generation) = context.config_generation {
            let s = self.snapshot(Some(generation))?;
            let release = if context.durable {
                self.execution_release(&context.run_id, context)?
            } else {
                self.settings.release.clone()
            };
            let graph = self.workflow_at(workflow, &release, context.explicit_reply)?;
            self.check_graph_step(&s, graph, node, field, value)?;
        }
        Ok(())
    }
    fn call(
        &self,
        target: &ComponentCall,
        input: Value,
        context: &Invocation,
    ) -> Result<agent360_core::TaskOutcome> {
        context.check_control()?;
        let release = if context.durable
            && matches!(
                target,
                ComponentCall::FanOut { .. } | ComponentCall::Workflow { .. }
            ) {
            self.execution_release(&context.run_id, context)?
        } else {
            self.settings.release.clone()
        };
        self.validate_call(target, &release)?;
        self.record_use(context, target)?;
        let operation = match target {
            ComponentCall::Agent { .. } => telemetry::AGENT,
            ComponentCall::Tool { .. }
            | ComponentCall::ConnectedApp { .. }
            | ComponentCall::Mcp { .. } => telemetry::TOOL,
            ComponentCall::Workflow { .. } | ComponentCall::FanOut { .. } => telemetry::SUBWORKFLOW,
            ComponentCall::Delivery { .. } => telemetry::DELIVERY,
            ComponentCall::NotificationBatch { .. } => telemetry::SUBWORKFLOW,
            ComponentCall::Model { .. } => telemetry::MODEL,
            ComponentCall::Delegate { .. } => telemetry::DELEGATION,
            ComponentCall::Remember { .. } => telemetry::MEMORY,
        };
        let mut signal = context
            .trace
            .as_ref()
            .map(|c| telemetry::Operation::continue_from(operation, c))
            .unwrap_or_else(|| telemetry::Operation::start(operation));
        let run = &context.run_id;
        match target {
            ComponentCall::Agent { key }
            | ComponentCall::Tool { key }
            | ComponentCall::Workflow { key } => signal.identify(run, &[key]),
            ComponentCall::ConnectedApp { app, operation } => {
                signal.identify(run, &["app", app, operation])
            }
            ComponentCall::Mcp { server, tool } => signal.identify(run, &["mcp", server, tool]),
            ComponentCall::Model { provider, model } => signal.identify(run, &[provider, model]),
            ComponentCall::NotificationBatch { sink } => signal.identify(run, &["notify", sink]),
            ComponentCall::Delivery { sink } => signal.identify(run, &[sink]),
            ComponentCall::Delegate { target, .. } => signal.identify(run, &[target]),
            ComponentCall::FanOut { workflow, .. } => signal.identify(run, &[workflow]),
            ComponentCall::Remember { agent } => signal.identify(run, &[agent]),
        }
        let _context = signal.enter_context();
        let mut execution_context = context.clone();
        execution_context.trace = Some(signal.context());
        let context = &execution_context;
        let result = match target {
            ComponentCall::NotificationBatch { sink } => {
                return observed_task(
                    &mut signal,
                    self.prepare_notifications(sink, input, context),
                );
            }
            ComponentCall::FanOut { workflow, options } => {
                return observed_task(&mut signal, self.fan_out(workflow, options, input, context));
            }
            ComponentCall::Delivery { sink } => {
                return observed_task(&mut signal, self.deliver(sink, input, context));
            }
            ComponentCall::Remember { agent } => {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Fact {
                    id: String,
                    content: String,
                }
                let fact: Fact = serde_json::from_value(input).map_err(|e| Error(e.to_string()))?;
                let caller = crate::VerifiedCaller::new(context.caller.clone())?;
                let at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                self.remember(&caller, agent, &fact.id, &fact.content, at)?;
                serde_json::json!({"persisted":fact.id})
            }
            ComponentCall::Agent { key } => {
                let text = input
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| input.to_string());
                if let Some(crate::AgentPolicy {
                    strategy: crate::AgentStrategy::Workflow { key: workflow },
                    ..
                }) = self.policy(key)
                {
                    let selected = self.selected_context(key, &text, context)?;
                    let run = self.run_agent_graph(key, workflow, selected, context)?;
                    if matches!(
                        run.status,
                        agent360_core::RunStatus::WaitingForApproval
                            | agent360_core::RunStatus::Paused
                    ) {
                        signal.outcome(telemetry::PAUSED);
                        return Ok(agent360_core::TaskOutcome::Awaiting { child_run: run.id });
                    }
                    run.output.ok_or_else(|| {
                        Error(run.error.unwrap_or_else(|| "agent graph failed".into()))
                    })?
                } else {
                    let mut caller = context.clone();
                    caller.waiting_child = Default::default();
                    let reply = self.invoke_with_context(key, &text, &caller);
                    let wait = caller
                        .waiting_child
                        .lock()
                        .map_err(|_| Error("call interrupted".into()))?
                        .take();
                    if let Some(child_run) = wait {
                        signal.outcome(telemetry::PAUSED);
                        return Ok(agent360_core::TaskOutcome::Awaiting { child_run });
                    }
                    Value::String(reply?)
                }
            }
            ComponentCall::Tool { key } => {
                if context.disabled_tools.contains(key) {
                    return Err(Error("tool unavailable".into()));
                }
                let tool = if let Some(previous) = self.prior_tool(context, key)? {
                    previous
                } else {
                    self.settings
                        .selected
                        .bodies
                        .get(key)
                        .or_else(|| self.tools.get(key))
                        .ok_or_else(|| Error("tool unavailable".into()))?
                        .as_ref()
                };
                let edges = tool.references();
                let mut nested = context.clone();
                if nested.composition_revision.is_some() || nested.service_revision.is_some() {
                    nested.placement_path.push(format!(
                        "{}/{}",
                        crate::component_target(target.clone()),
                        key.rsplit('/').next().unwrap_or(key)
                    ));
                }
                tool.invoke_scoped(
                    input,
                    &nested,
                    agent360_core::composition::RunProject::new(self, &nested, &edges),
                )?
            }
            ComponentCall::Model { provider, model } => {
                let request = ModelRequest {
                    control: context.control.clone(),
                    model: model.clone(),
                    messages: vec![Message::text(
                        Role::User,
                        input
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| input.to_string()),
                    )],
                    tools: vec![],
                    options: Default::default(),
                    extensions: Value::Null,
                };
                let response = self.providers[provider].complete_checked(&request)?;
                response.validate(self.providers[provider].descriptor().id)?;
                serde_json::to_value(response).map_err(|e| Error(e.to_string()))?
            }
            ComponentCall::Workflow { key } => {
                let mut child = context.clone();
                child.parent_step = Some(context.step_id.clone());
                child.parent_run = Some(context.run_id.clone());
                child.trace = Some(signal.context());
                let id = format!("{}/{}", context.run_id, context.step_id);
                let run = if context.durable {
                    self.run_workflow(key, &id, input, child)?
                } else {
                    self.execute_workflow(key, input, child)?
                };
                if matches!(
                    run.status,
                    agent360_core::RunStatus::WaitingForApproval | agent360_core::RunStatus::Paused
                ) {
                    signal.outcome(telemetry::PAUSED);
                    return Ok(agent360_core::TaskOutcome::Awaiting { child_run: id });
                }
                run.output.ok_or_else(|| {
                    Error(
                        run.error
                            .unwrap_or_else(|| format!("nested workflow did not complete: {id}")),
                    )
                })?
            }
            ComponentCall::ConnectedApp { app, operation } => {
                self.protected_call(&format!("connected-app/{app}"), operation, input, context)?
            }
            ComponentCall::Mcp { server, tool }
                if self
                    .settings
                    .selected
                    .plan
                    .services
                    .definitions
                    .contains_key(&format!("mcp-server/{server}")) =>
            {
                self.protected_call(&format!("mcp-server/{server}"), tool, input, context)?
            }
            ComponentCall::Mcp { server, tool } => self
                .settings
                .selected
                .servers
                .get(server)
                .or_else(|| self.mcp.get(server))
                .ok_or_else(|| Error("server unavailable".into()))?
                .invoke(
                    tool,
                    input,
                    &format!("{}/{}", context.run_id, context.step_id),
                )?,
            ComponentCall::Delegate { parent, target } => Value::String(
                self.delegate(
                    parent,
                    target,
                    input
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| input.to_string())
                        .as_str(),
                    context,
                )?,
            ),
        };
        signal.success();
        Ok(agent360_core::TaskOutcome::Completed(result))
    }
}

fn observed_task(
    signal: &mut telemetry::Operation,
    result: Result<agent360_core::TaskOutcome>,
) -> Result<agent360_core::TaskOutcome> {
    if let Ok(outcome) = &result {
        signal.outcome(match outcome {
            agent360_core::TaskOutcome::Completed(_) => telemetry::SUCCESS,
            agent360_core::TaskOutcome::Awaiting { .. }
            | agent360_core::TaskOutcome::AwaitingChildren { .. } => telemetry::PAUSED,
            agent360_core::TaskOutcome::Failed { .. } => telemetry::FAILURE,
        });
    }
    result
}
