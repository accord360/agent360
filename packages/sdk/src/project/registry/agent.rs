use super::*;
use crate::authoring::{AgentTool, AttachedProcessor, Named};

impl ProjectBuilder {
    fn first_attachment(
        &mut self,
        kind: &str,
        name: &str,
        owner: &'static str,
        agent: &'static str,
    ) -> Result<bool> {
        let key = format!("{kind}/{name}");
        if let Some(&(prior, consumer)) = self.attachments.get(&key) {
            if prior != owner || consumer == agent || owner == "agent360_sdk::CodeMode" {
                return Err(Error(format!(
                    "conflicting {key} from {prior} on {consumer} and {owner} on {agent}"
                )));
            }
            return Ok(false);
        }
        self.attachments.insert(key, (owner, agent));
        Ok(true)
    }
}

pub(super) type WorkspaceMessage =
    fn(String, &AgentContext<'_>, &RuntimeWorkspaceView<'_>) -> Result<String>;
pub(super) type Message = fn(String, &AgentContext<'_>) -> Result<String>;
#[derive(Clone, Copy)]
pub(super) enum Handler {
    Registration(fn(AgentOptions) -> AgentRegistration<'static>),
    Workspace(
        WorkspaceMessage,
        &'static str,
        Option<(&'static str, Message)>,
    ),
    Message(Message, &'static str),
}

/// A typed declaration whose stable ID and source come from its owner.
pub struct LlmAgent {
    agent: ProjectAgent,
    tools: Vec<AgentTool>,
    processors: Vec<AttachedProcessor>,
    memory: Option<Named<crate::AgentMemory>>,
    settings: Option<AgentSettings>,
    evidence: Vec<ProjectResource>,
    description: &'static str,
    message: Option<Message>,
    workspace_message: Option<WorkspaceMessage>,
    command: Option<(&'static str, Message)>,
    bindings: Vec<(String, Arc<dyn Tool>)>,
}
impl LlmAgent {
    pub fn new(display: &str) -> Self {
        let unset = ProjectSource::new("", "");
        Self {
            memory: None,
            tools: vec![],
            processors: vec![],
            settings: None,
            evidence: vec![],
            agent: ProjectAgent::new("", unset, unset, "").display_name(display),
            description: "",
            message: None,
            workspace_message: None,
            command: None,
            bindings: vec![],
        }
    }
    pub fn instructions(mut self, prompt: ProjectSource) -> Self {
        self.agent.prompt = prompt;
        self
    }
    pub fn description(mut self, description: &'static str) -> Self {
        self.description = description;
        self
    }
    pub fn model_profile(mut self, id: &str) -> Self {
        self.agent.model = id.to_owned();
        self
    }
    pub fn approve_profile(mut self, id: &str) -> Self {
        self.agent = self.agent.approve_profile(id);
        self
    }
    /// Prefer an explicitly approved alternative on hosts that bind it.
    /// A fixture host with an inactive provider keeps the base model.
    pub fn prefer_profile(mut self, id: &str) -> Self {
        self.agent.preferred_profile = Some(id.to_owned());
        self
    }
    pub fn require_model(mut self, needs: agent360_core::ModelNeeds) -> Self {
        self.agent = self.agent.require_model(needs);
        self
    }
    /// Attach a named policy and select it with this agent.
    pub fn bind_memory(mut self, policy: Named<crate::AgentMemory>) -> Self {
        self.agent = self.agent.memory(policy.name);
        self.memory = Some(policy);
        self
    }
    /// Reference a policy selected separately by the project.
    pub fn memory(mut self, id: &str) -> Self {
        self.memory = None;
        self.agent = self.agent.memory(id);
        self
    }
    pub fn channels(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.agent
            .policy
            .surfaces
            .extend(ids.into_iter().map(Into::into));
        self
    }
    pub fn tools(mut self, tools: impl IntoIterator<Item = AgentTool>) -> Self {
        for tool in tools {
            self.agent = self.agent.tool(&tool.registration.0);
            self.tools.push(tool);
        }
        self
    }
    pub fn processors(mut self, processors: impl IntoIterator<Item = AttachedProcessor>) -> Self {
        for processor in processors {
            self.agent = self.agent.processor(processor.definition.name);
            self.processors.push(processor);
        }
        self
    }
    pub fn network(mut self, agents: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.agent = self.agent.network(agents);
        self
    }
    pub fn tool(mut self, id: &str) -> Self {
        self.agent = self.agent.tool(id);
        self
    }
    /// Expose selected step or workflow logic as a tool at this agent only.
    pub fn bind_tool(mut self, binding: (String, Arc<dyn Tool>)) -> Self {
        self.agent = self.agent.tool(&binding.0);
        self.bindings.push(binding);
        self
    }
    pub fn hooks(mut self, hooks: crate::TurnHooks) -> Self {
        self.agent.policy.execution.hooks = hooks;
        self
    }
    pub fn metadata(mut self, metadata: serde_json::Value) -> Self {
        self.agent.policy.execution.metadata = metadata;
        self
    }
    pub fn error_processors(mut self, errors: crate::ErrorProcessors) -> Self {
        self.agent.policy.execution.errors = errors;
        self
    }
    /// Review a retained value for Studio. The last argument identifies a result.
    pub fn inspect_tool_history(
        mut self,
        project: fn(&str, &Value, bool) -> Option<Value>,
    ) -> Self {
        self.agent.policy.execution.inspect_tool_history = Some(project);
        self
    }
    pub fn tool_policy(mut self, policy: ToolPolicy) -> Self {
        self.agent.policy.execution.tools = policy;
        self
    }
    pub fn processor(mut self, id: &str) -> Self {
        self.agent = self.agent.processor(id);
        self
    }
    pub fn workspace(
        mut self,
        id: &str,
        access: impl FnOnce(crate::mounted::Requested) -> crate::mounted::Requested,
    ) -> Self {
        self.agent = self.agent.workspace(id, access);
        self
    }
    pub fn sandbox(
        mut self,
        id: &str,
        workspace: &str,
        access: impl FnOnce(crate::mounted::Requested) -> crate::mounted::Requested,
    ) -> Self {
        self.agent = self.agent.sandbox(id, workspace, access);
        self
    }
    pub fn uses(mut self, kind: &str, id: &str) -> Self {
        self.agent = self.agent.uses(kind, id);
        self
    }
    pub fn settings(mut self, settings: AgentSettings) -> Self {
        self.settings = Some(settings);
        self
    }
    pub fn continuation(mut self, id: &str, source: ProjectSource, tool: &str) -> Self {
        self.evidence.push(
            ProjectResource::new(
                "continuation",
                id,
                source,
                serde_json::json!({"type":"object"}),
            )
            .requires("tool", tool)
            .writer(SourceWriter::Rust),
        );
        self.uses("continuation", id)
    }
    pub fn limits(mut self, model_calls: usize) -> Self {
        self.agent = self.agent.max_model_calls(model_calls);
        self
    }
    pub fn on_message(mut self, workflow: &str) -> Self {
        self.agent = self.agent.message_flow(workflow);
        self
    }
    /// Only open the workspace for a matching command. Verified continuations
    /// and all ordinary messages retain their original handler.
    pub fn workspace_command(
        mut self,
        prefix: &'static str,
        handler: WorkspaceMessage,
        ordinary: Message,
    ) -> Self {
        self.command = Some((prefix, ordinary));
        self.workspace_message = Some(handler);
        self
    }
    pub fn handle_workspace(mut self, handler: WorkspaceMessage) -> Self {
        self.workspace_message = Some(handler);
        self
    }
    pub fn handle(mut self, handler: Message) -> Self {
        self.message = Some(handler);
        self
    }
    pub fn test_model(mut self) -> Self {
        self.agent = self.agent.test_model();
        self
    }
}
impl Named<LlmAgent> {
    pub fn select_agent(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
        let LlmAgent {
            mut agent,
            tools,
            processors,
            memory,
            settings,
            mut evidence,
            bindings,
            message,
            workspace_message,
            command,
            description,
        } = self.value;
        if agent.display.as_deref().is_none_or(|d| d.trim().is_empty())
            || agent.prompt.text.trim().is_empty()
            || agent.model.is_empty()
        {
            return Err(Error(format!(
                "agent/{} requires a display name, instructions and model",
                self.name
            )));
        }
        if message.is_some() && workspace_message.is_some() {
            return Err(Error("duplicate message handlers".into()));
        }
        if (message.is_some() || workspace_message.is_some()) && agent.route.is_none() {
            return Err(Error(
                "custom message handler requires a message workflow".into(),
            ));
        }
        agent.id = self.name.to_owned();
        agent.source = self.source;
        agent.handler = message
            .map(|handler| Handler::Message(handler, description))
            .or_else(|| workspace_message.map(|h| Handler::Workspace(h, description, command)));
        let mut builder = builder;
        let mut seen = std::collections::BTreeSet::new();
        for tool in tools {
            if !seen.insert(tool.registration.0.clone()) {
                return Err(Error(format!(
                    "duplicate tool {} on {}",
                    tool.registration.0, self.name
                )));
            }
            if builder.first_attachment("tool", &tool.registration.0, tool.owner, self.name)? {
                builder = builder.tool(tool.registration, tool.source);
            }
        }
        seen.clear();
        for processor in processors {
            if !seen.insert(processor.definition.name.to_owned()) {
                return Err(Error(format!(
                    "duplicate processor {} on {}",
                    processor.definition.name, self.name
                )));
            }
            if builder.first_attachment(
                "processor",
                processor.definition.name,
                processor.owner,
                self.name,
            )? {
                builder = processor.definition.select_processor(builder)?;
            }
        }
        if let Some(policy) = memory {
            builder = policy.select_memory(builder)?;
        }
        if let Some(settings) = settings {
            if agent.max_calls.is_some() {
                return Err(Error("conflicting model call limits".into()));
            }
            agent = agent.max_model_calls(settings.calls(self.name)?);
            evidence.extend(settings.inputs);
        }
        for resource in evidence {
            if !agent
                .resources
                .contains(&format!("{}/{}", resource.kind, resource.id))
                && resource.kind != "configuration"
            {
                agent = agent.uses(&resource.kind, &resource.id);
            }
            builder = builder.supporting(resource)?;
        }
        for (name, tool) in bindings {
            if tool.binding().is_none()
                || tool.references().len() != 1
                || tool.definition().description.trim().is_empty()
            {
                return Err(Error(format!(
                    "agent/{}: expected a named callable binding for {name}",
                    self.name
                )));
            }
            builder
                .extensions
                .owners
                .insert(name.clone(), self.name.to_owned());
            builder = builder.tool((name, tool), self.source);
        }
        Ok(builder.agent(agent))
    }
}

pub enum AgentProcessor {
    Model(ModelProcessor),
    Hook(Arc<dyn Processor>),
}
impl Named<AgentProcessor> {
    pub fn select_processor(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(match self.value {
            AgentProcessor::Model(hook) => builder.model_processor(self.name, hook, self.source),
            AgentProcessor::Hook(hook) => builder.add(
                "processor",
                self.name,
                self.source,
                Definition::Processor(hook),
            ),
        })
    }
}
type BindReply = Box<dyn FnOnce(ProjectBuilder) -> ProjectBuilder>;
pub struct AgentChannel {
    replies: Option<BindReply>,
    surface: ChatSurface,
    event: Option<TriggerPreset>,
}
impl AgentChannel {
    pub fn inbound_event(&self) -> Option<TriggerPreset> {
        self.event
    }
    pub fn event(mut self, event: TriggerPreset) -> Self {
        self.event = Some(event);
        self
    }
    pub fn replies<T: 'static>(
        mut self,
        name: &'static str,
        source: ProjectSource,
        policy: fn(&T) -> ReplyPolicy,
    ) -> Self {
        self.replies = Some(Box::new(move |b| {
            b.on_binding(name, move |b, t: &T| {
                Ok(b.reply_policy(name, policy(t), source))
            })
        }));
        self
    }
    pub fn web() -> Self {
        Self {
            replies: None,
            surface: ChatSurface::Web,
            event: None,
        }
    }
    pub fn slack() -> Self {
        Self {
            replies: None,
            surface: ChatSurface::Slack,
            event: Some(crate::builtins::SLACK_MESSAGE),
        }
    }
}
impl Named<AgentChannel> {
    pub fn select_channel(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        builder
            .routing
            .channel(self.name, self.value.event, self.source)?;
        if let Some(bind) = self.value.replies {
            builder = bind(builder);
        }
        Ok(builder.surface(self.name, self.value.surface, self.source))
    }
}
