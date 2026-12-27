//! Application composition above the executor-neutral core and runtime.
use crate::{Agent, execute};
use agent360_core::{Error, Executor, ModelProvider, Result, RunRecord, RunStore, Tool};
use agent360_runtime::Runtime;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    Agent,
    Executor,
    Workflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentInfo<'a> {
    pub key: &'a str,
    pub kind: ComponentKind,
}

pub(crate) struct Component<'a> {
    kind: ComponentKind,
    pub(crate) agent: Option<Agent>,
    pub(crate) executor: Box<dyn Executor + 'a>,
}

struct RegisteredAgent<'a> {
    agent: Agent,
    provider: &'a dyn ModelProvider,
    tools: Vec<&'a dyn Tool>,
}
impl Executor for RegisteredAgent<'_> {
    fn execute_in(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
        host: Option<&dyn agent360_core::StepHost>,
    ) -> agent360_core::ExecutionReport {
        crate::model_loop::execute_report_in(
            &self.agent,
            self.provider,
            &self.tools,
            input,
            context,
            host,
        )
    }
    fn tool_contracts(&self) -> Vec<(agent360_core::ToolDefinition, Option<serde_json::Value>)> {
        self.tools
            .iter()
            .map(|tool| (tool.definition(), tool.output_schema()))
            .collect()
    }
    fn tool_definitions(&self) -> Vec<agent360_core::ToolDefinition> {
        self.tools.iter().map(|t| t.definition()).collect()
    }
    fn execute_report(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> agent360_core::ExecutionReport {
        crate::model_loop::execute_report_with_context(
            &self.agent,
            self.provider,
            &self.tools,
            input,
            context,
        )
    }
    fn execute_with_context(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> Result<String> {
        crate::model_loop::execute_report_with_context(
            &self.agent,
            self.provider,
            &self.tools,
            input,
            context,
        )
        .result
    }
    fn execute(&self, input: &str) -> Result<String> {
        execute(&self.agent, self.provider, &self.tools, input)
    }
}

/// One application's named executables and shared runtime/store.
///
/// Unlike the per-agent `AgentLoop`, this root composes multiple agents and custom
/// executors. Configurations/executors are owned; provider/tool resources may be
/// borrowed and must outlive the root. Keys are exact, nonblank strings in one
/// namespace. `Agent.name` is descriptive; the registered key controls lookup.
/// This is a synchronous local host, not an HTTP server or durable worker.
pub struct Application<'a, S> {
    pub(crate) composition_pin: Option<String>,
    pub(crate) workspace: crate::Workspace,
    pub(crate) converters: BTreeMap<String, std::sync::Arc<dyn crate::messaging::SurfaceConverter>>,
    pub(crate) private_policy: Option<crate::messaging::SharedPolicy>,
    pub(crate) shared_policy: Option<crate::messaging::SharedPolicy>,
    pub(crate) message_actions: BTreeMap<String, crate::messaging::ActionHandler>,
    pub(crate) display_application: Option<String>,
    pub(crate) components: BTreeMap<String, Component<'a>>,
    pub(crate) runtime: Runtime<S>,
    // Durable SDK execution plans are not project workflows.
    pub(crate) sdk_plans: BTreeMap<String, crate::Graph>,
    pub(crate) retired_hooks: BTreeMap<(String, String), crate::TriggeredWorkflow>,
    pub(crate) retired_generation: BTreeMap<(String, String), crate::Graph>,
    pub(crate) recovery: BTreeMap<(String, String), crate::Graph>,
    pub(crate) generation_only: BTreeMap<String, crate::Graph>,
    pub(crate) workflows: BTreeMap<String, std::sync::Arc<agent360_runtime::graph::Graph>>,
    pub(crate) tool_contracts: BTreeMap<String, crate::registry::ToolContract>,
    pub(crate) tools: BTreeMap<String, std::sync::Arc<dyn Tool>>,
    pub(crate) providers: BTreeMap<String, std::sync::Arc<dyn ModelProvider>>,
    pub(crate) mcp: BTreeMap<String, std::sync::Arc<dyn agent360_core::McpServer>>,
    pub(crate) delivery_sinks: BTreeMap<String, std::sync::Arc<dyn agent360_core::DeliverySink>>,
    pub(crate) notification_routes: BTreeMap<String, crate::notifications::NotificationRoute>,
    pub(crate) fanout_lock: std::sync::Mutex<()>,
    pub(crate) authorizer: Option<std::sync::Arc<dyn crate::Authorizer>>,
    pub(crate) release_graphs: BTreeMap<String, serde_json::Value>,
    pub(crate) serving: Option<crate::git::RunPin>,
    pub(crate) settings: crate::RuntimeSettings,
    pub(crate) surfaces: BTreeMap<String, crate::ChatSurface>,
    pub(crate) triggers: BTreeMap<String, crate::Trigger>,
    pub(crate) triggered_workflows: BTreeMap<(String, Option<String>), crate::TriggeredWorkflow>,
    pub(crate) conversations: Option<std::sync::Arc<dyn agent360_core::StateStore>>,
    pub(crate) memory: Option<std::sync::Arc<dyn agent360_core::StateStore>>,
    pub(crate) controls:
        std::sync::Mutex<BTreeMap<String, (agent360_core::ExecutionControl, usize)>>,
}
impl<'a, S: RunStore> Application<'a, S> {
    pub fn new(store: S) -> Self {
        Self {
            composition_pin: None,
            workspace: Default::default(),
            display_application: None,
            converters: Default::default(),
            private_policy: None,
            shared_policy: None,
            message_actions: Default::default(),
            components: BTreeMap::new(),
            runtime: Runtime::new(store),
            workflows: BTreeMap::new(),
            sdk_plans: BTreeMap::new(),
            retired_hooks: BTreeMap::new(),
            retired_generation: BTreeMap::new(),
            recovery: BTreeMap::new(),
            generation_only: BTreeMap::new(),
            tools: BTreeMap::new(),
            tool_contracts: BTreeMap::new(),
            providers: BTreeMap::new(),
            mcp: BTreeMap::new(),
            delivery_sinks: BTreeMap::new(),
            fanout_lock: Default::default(),
            notification_routes: BTreeMap::new(),
            authorizer: None,
            serving: None,
            release_graphs: Default::default(),
            settings: crate::RuntimeSettings::default(),
            surfaces: BTreeMap::new(),
            triggers: BTreeMap::new(),
            triggered_workflows: BTreeMap::new(),
            conversations: None,
            memory: None,
            controls: Default::default(),
        }
    }

    /// Register an owned default agent using shared provider/tool references.
    pub fn register_agent(
        &mut self,
        key: impl Into<String>,
        agent: Agent,
        provider: &'a dyn ModelProvider,
        tools: Vec<&'a dyn Tool>,
    ) -> Result<()> {
        let key = key.into();
        let definition = agent.clone();
        self.register(
            key.clone(),
            ComponentKind::Agent,
            RegisteredAgent {
                agent,
                provider,
                tools,
            },
        )?;
        self.components
            .get_mut(&key)
            .expect("registered agent")
            .agent = Some(definition);
        Ok(())
    }

    /// Own shared resources, allowing an application to be hosted by static HTTP adapters.
    pub fn register_owned_agent(
        &mut self,
        key: impl Into<String>,
        agent: Agent,
        provider: std::sync::Arc<dyn ModelProvider>,
        tools: Vec<std::sync::Arc<dyn Tool>>,
    ) -> Result<()> {
        let key = key.into();
        let definition = agent.clone();
        self.register(
            key.clone(),
            ComponentKind::Agent,
            OwnedAgent {
                agent,
                provider,
                tools,
            },
        )?;
        self.components
            .get_mut(&key)
            .expect("registered agent")
            .agent = Some(definition);
        Ok(())
    }

    /// Register a function-backed agent while retaining its public agent metadata.
    pub fn register_handler_agent(
        &mut self,
        key: impl Into<String>,
        agent: Agent,
        executor: impl Executor + 'a,
    ) -> Result<()> {
        let key = key.into();
        self.register(key.clone(), ComponentKind::Agent, executor)?;
        self.components
            .get_mut(&key)
            .expect("registered agent")
            .agent = Some(agent);
        Ok(())
    }

    /// Register an independently authored core executor without default Agent config.
    pub fn register_executor(
        &mut self,
        key: impl Into<String>,
        executor: impl Executor + 'a,
    ) -> Result<()> {
        self.register(key.into(), ComponentKind::Executor, executor)
    }

    fn register(
        &mut self,
        key: String,
        kind: ComponentKind,
        executor: impl Executor + 'a,
    ) -> Result<()> {
        if self.workflows.contains_key(&key) || self.components.contains_key(&key) {
            return Err(Error(format!("component already registered: {key}")));
        }
        if key.trim().is_empty() {
            return Err(Error("component key must not be blank".into()));
        }
        if kind == ComponentKind::Agent {
            self.install_tools(executor.tool_contracts().into_iter().map(|(tool, output)| {
                (
                    tool.name,
                    crate::registry::ToolContract {
                        input: tool.input_schema,
                        output,
                    },
                )
            }))?;
        }
        self.components.insert(
            key,
            Component {
                kind,
                agent: None,
                executor: Box::new(executor),
            },
        );
        Ok(())
    }

    /// Stable application namespace for adapter-owned state.
    pub fn application_key(&self) -> &str {
        &self.settings.application
    }

    pub fn agent_definition(&self, key: &str) -> Result<&Agent> {
        self.components
            .get(key)
            .and_then(|c| c.agent.as_ref())
            .ok_or_else(|| Error("agent not found".into()))
    }
    /// List registered keys and kinds in lexicographic key order.
    pub fn components(&self) -> Vec<ComponentInfo<'_>> {
        let mut values: Vec<_> = self
            .components
            .iter()
            .map(|(key, c)| ComponentInfo { key, kind: c.kind })
            .collect();
        values.extend(self.workflows.keys().map(|key| ComponentInfo {
            key,
            kind: ComponentKind::Workflow,
        }));
        values.sort_by_key(|c| c.key);
        values
    }

    /// Registered tool keys in lexicographic order.
    pub fn tool_keys(&self) -> impl Iterator<Item = &str> {
        self.tools.keys().map(String::as_str)
    }
    /// Registered surface keys in lexicographic order.
    pub fn surface_keys(&self) -> impl Iterator<Item = &str> {
        self.surfaces.keys().map(String::as_str)
    }
    /// Registered trigger keys in lexicographic order.
    pub fn trigger_keys(&self) -> impl Iterator<Item = &str> {
        self.triggers.keys().map(String::as_str)
    }

    /// Borrow the selected executor for direct, unrecorded use.
    pub fn get(&self, key: &str) -> Result<ComponentHandle<'_, 'a, S>> {
        let (key, _) = self
            .components
            .get_key_value(key)
            .ok_or_else(|| Error(format!("component not found: {key}")))?;
        Ok(ComponentHandle { app: self, key })
    }

    /// Invoke directly. This creates no run record or lifecycle events.
    pub fn invoke(&self, key: &str, input: &str) -> Result<String> {
        self.invoke_with_context(key, input, &agent360_core::Invocation::default())
    }

    /// Invoke through the runtime. Run IDs are unique across this store, not per key.
    /// Execution failures return a failed RunRecord; lookup/storage failures return Err.
    /// Records retain the current schema and do not yet persist the component key.
    pub fn run(&self, key: &str, run_id: &str, input: &str) -> Result<RunRecord> {
        let mut context = agent360_core::Invocation::default();
        self.prepare_control(run_id, &mut context)?;
        self.runtime
            .run_with_context(run_id, &self.get(key)?, input, context)
    }

    pub fn get_run(&self, run_id: &str) -> Result<RunRecord> {
        self.runtime.store().get(run_id)
    }
}

/// A lookup handle preserves application-level agent strategy and policy.
pub struct ComponentHandle<'app, 'resources, S> {
    app: &'app Application<'resources, S>,
    key: &'app str,
}
impl<S: RunStore> Executor for ComponentHandle<'_, '_, S> {
    fn execute_with_context(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> Result<String> {
        self.app.invoke_with_context(self.key, input, context)
    }
    fn execute(&self, input: &str) -> Result<String> {
        self.app.invoke(self.key, input)
    }
}

struct OwnedAgent {
    agent: Agent,
    provider: std::sync::Arc<dyn ModelProvider>,
    tools: Vec<std::sync::Arc<dyn Tool>>,
}
impl Executor for OwnedAgent {
    fn execute_in(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
        host: Option<&dyn agent360_core::StepHost>,
    ) -> agent360_core::ExecutionReport {
        let tools: Vec<&dyn Tool> = self.tools.iter().map(AsRef::as_ref).collect();
        crate::model_loop::execute_report_in(
            &self.agent,
            self.provider.as_ref(),
            &tools,
            input,
            context,
            host,
        )
    }
    fn tool_contracts(&self) -> Vec<(agent360_core::ToolDefinition, Option<serde_json::Value>)> {
        self.tools
            .iter()
            .map(|tool| (tool.definition(), tool.output_schema()))
            .collect()
    }
    fn tool_definitions(&self) -> Vec<agent360_core::ToolDefinition> {
        self.tools.iter().map(|t| t.definition()).collect()
    }
    fn execute_report(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> agent360_core::ExecutionReport {
        let tools: Vec<_> = self.tools.iter().map(|t| t.as_ref()).collect();
        crate::model_loop::execute_report_with_context(
            &self.agent,
            self.provider.as_ref(),
            &tools,
            input,
            context,
        )
    }
    fn execute(&self, input: &str) -> Result<String> {
        self.execute_with_context(input, &agent360_core::Invocation::default())
    }
    fn execute_with_context(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> Result<String> {
        let tools: Vec<_> = self.tools.iter().map(|t| t.as_ref()).collect();
        crate::model_loop::execute_report_with_context(
            &self.agent,
            self.provider.as_ref(),
            &tools,
            input,
            context,
        )
        .result
    }
}

/// Explicit per-call input envelope. Chat history may contain text only.
pub enum AgentInput {
    Text(String),
    Messages(Vec<agent360_core::Message>),
    Structured(serde_json::Value),
}
impl<S: RunStore> ComponentHandle<'_, '_, S> {
    pub fn generate(&self, input: impl Into<String>) -> Result<String> {
        self.request(AgentInput::Text(input.into()))
    }
    pub fn generate_object<O: serde::de::DeserializeOwned + schemars::JsonSchema + 'static>(
        &self,
        input: impl Into<String>,
    ) -> Result<O> {
        self.request(AgentInput::Text(input.into()))
    }
    pub fn request<O: serde::de::DeserializeOwned + schemars::JsonSchema + 'static>(
        &self,
        input: AgentInput,
    ) -> Result<O> {
        self.app.agent_definition(self.key)?;
        let mut ctx = agent360_core::Invocation::default();
        let text = match input {
            AgentInput::Text(t) => t,
            AgentInput::Messages(mut m) => {
                if m.len() > 64
                    || m.iter().enumerate().any(|(i, v)| {
                        v.role
                            != if i % 2 == 0 {
                                agent360_core::Role::User
                            } else {
                                agent360_core::Role::Assistant
                            }
                            || v.content
                                .iter()
                                .any(|c| !matches!(c, agent360_core::ContentBlock::Text { .. }))
                    })
                {
                    return Err(Error("invalid message roles".into()));
                }
                let last = m
                    .pop()
                    .filter(|v| v.role == agent360_core::Role::User)
                    .ok_or_else(|| Error("expected user turn".into()))?;
                ctx.history = m;
                last.text_content()
            }
            AgentInput::Structured(v) => v.to_string(),
        };
        let is_text = std::any::TypeId::of::<O>() == std::any::TypeId::of::<String>();
        if !is_text {
            let mut schema = schemars::schema_for!(O).to_value();
            if let Some(obj) = schema.as_object_mut() {
                obj.remove("$schema");
            }
            crate::agent_schema::compile("output", &schema)?;
            ctx.requested_result = Some(schema);
        }
        let answer = self.app.invoke_with_context(self.key, &text, &ctx)?;
        let bad = || Error("invalid agent result".into());
        let value = if is_text {
            serde_json::Value::String(answer)
        } else {
            serde_json::from_str(&answer).map_err(|_| bad())?
        };
        serde_json::from_value(value).map_err(|_| bad())
    }
}
