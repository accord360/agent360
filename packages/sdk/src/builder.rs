use crate::*;
use agent360_providers::{AnthropicProvider, BedrockProvider, GeminiProvider, OpenAiProvider};
use std::{collections::BTreeSet, sync::Arc};

/// An owned provider binding. Clones share the client, not the per-agent options.
#[derive(Clone)]
pub struct Model {
    pub(crate) agent_fixtures: Option<fn(&str) -> Result<Model>>,
    pub(crate) provider: Arc<dyn ModelProvider>,
    pub(crate) id: String,
    pub(crate) options: GenerationOptions,
    pub(crate) profile: Option<ProfileDefaults>,
    pub(crate) deployment: Option<(usize, BTreeSet<String>)>,
}
impl Model {
    pub fn new(provider: impl ModelProvider + 'static, id: impl Into<String>) -> Self {
        Self::shared(Arc::new(provider), id)
    }
    pub fn shared(provider: Arc<dyn ModelProvider>, id: impl Into<String>) -> Self {
        Self {
            agent_fixtures: None,
            provider,
            id: id.into(),
            profile: None,
            options: Default::default(),
            deployment: None,
        }
    }
    /// Select a per-agent test double when a shared offline profile is bound.
    pub fn with_agent_fixtures(mut self, select: fn(&str) -> Result<Model>) -> Self {
        self.agent_fixtures = Some(select);
        self
    }
    pub fn options(mut self, options: GenerationOptions) -> Self {
        let required = std::mem::take(&mut self.options.required_operations);
        self.options = options;
        for operation in required {
            self = self.require(operation);
        }
        self
    }
    /// Host-approved limits for agents resolving this particular provider binding.
    pub fn project_limits(
        mut self,
        ceiling: usize,
        alternatives: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.deployment = Some((ceiling, alternatives.into_iter().map(Into::into).collect()));
        self
    }
    pub fn capabilities(&self) -> ModelCapabilities {
        self.provider.capabilities(&self.id)
    }
    pub fn require(mut self, operation: ModelOperation) -> Self {
        if !self.options.required_operations.contains(&operation) {
            self.options.required_operations.push(operation);
        }
        self
    }
    pub fn temperature(mut self, value: f64) -> Self {
        self.options.temperature = Some(value);
        self
    }
    pub fn max_tokens(mut self, limit: u32) -> Self {
        self.options.max_output_tokens = Some(limit);
        self
    }
    pub fn thinking(mut self, value: Thinking) -> Self {
        self.options.thinking = Some(value);
        self
    }
}

fn setting(name: &str) -> Result<String> {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| Error(format!("set {name} before selecting this provider")))
}
macro_rules! client {
    ($name:ident,$adapter:ident,$env:literal) => {
        pub struct $name($adapter);
        impl $name {
            pub fn new(key: ApiKey) -> Result<Self> {
                Ok(Self($adapter::new(key)?))
            }
            pub fn from_env() -> Result<Self> {
                Self::new(ApiKey::new(setting($env)?)?)
            }
            pub fn model(self, id: impl Into<String>) -> Model {
                Model::new(self.0, id)
            }
        }
    };
}
client!(Gemini, GeminiProvider, "GEMINI_API_KEY");
client!(Anthropic, AnthropicProvider, "ANTHROPIC_API_KEY");
client!(OpenAI, OpenAiProvider, "OPENAI_API_KEY");

pub struct Bedrock(BedrockProvider);
impl Bedrock {
    pub fn new(region: &str, key: ApiKey) -> Result<Self> {
        Ok(Self(BedrockProvider::new(region, key)?))
    }
    pub fn from_env() -> Result<Self> {
        Self::new(
            &setting("AWS_REGION")?,
            ApiKey::new(setting("AWS_BEARER_TOKEN_BEDROCK")?)?,
        )
    }
    pub fn model(self, id: impl Into<String>) -> Model {
        Model::new(self.0, id)
    }
}

pub struct AgentBuilder {
    agent: Agent,
    model: Option<Model>,
    tools: Vec<Arc<dyn Tool>>,
}
impl AgentBuilder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            agent: Agent::new(name, "", ""),
            model: None,
            tools: vec![],
        }
    }
    pub fn instructions(mut self, value: impl Into<String>) -> Self {
        self.agent.instructions = value.into();
        self
    }
    pub fn model(mut self, model: Model) -> Self {
        self.model = Some(model);
        self
    }
    /// Permit Studio to select additional compatible IDs on this agent's provider.
    pub fn studio_models(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.agent
            .policy
            .studio_models
            .extend(ids.into_iter().map(Into::into));
        self
    }
    /// Set ceilings for each default-loop turn, including hosted chat.
    pub fn turn_limits(mut self, limits: TurnLimits) -> Self {
        self.agent.policy.execution.limits = limits;
        self
    }
    pub fn processor(mut self, processor: impl Processor + 'static) -> Self {
        self.agent.policy.execution.processors.push(processor);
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
    pub fn tool_policy(mut self, policy: ToolPolicy) -> Self {
        self.agent.policy.execution.tools = policy;
        self
    }
    pub fn max_model_calls(mut self, max: usize) -> Self {
        self.agent.max_model_calls = max;
        self
    }
    pub fn policy(mut self, policy: AgentPolicy) -> Self {
        self.agent.policy = policy;
        self
    }
    pub fn short_term_memory(mut self, count: usize) -> Self {
        self.agent.policy.short_term_messages = count;
        self
    }
    pub fn long_term_memory(mut self, policy: LongTermMemory) -> Self {
        self.agent.policy.long_term = Some(policy);
        self
    }
    pub fn tool(self, registration: (String, Arc<dyn Tool>)) -> Self {
        self.shared_tool(registration.1)
    }
    pub fn shared_tool(mut self, tool: Arc<dyn Tool>) -> Self {
        self.tools.push(tool);
        self
    }
    pub fn build(mut self) -> Result<BuiltAgent> {
        let model = self
            .model
            .ok_or_else(|| Error("agent requires a model".into()))?;
        if self.agent.name.trim().is_empty()
            || model.id.trim().is_empty()
            || self.agent.max_model_calls == 0
        {
            return Err(Error(
                "agent requires a name, model ID and positive call limit".into(),
            ));
        }
        if self.agent.policy.long_term.as_ref().is_some_and(|m| {
            m.retention_seconds == 0
                || m.retrieve_limit == 0
                || m.max_entries == 0
                || m.retrieve_limit > m.max_entries
        }) {
            return Err(Error("invalid long-term memory limits".into()));
        }
        let mut names = BTreeSet::new();
        for tool in &self.tools {
            let name = tool.definition().name;
            if name.trim().is_empty() || !names.insert(name) {
                return Err(Error("blank or duplicate tool name".into()));
            }
        }
        model
            .capabilities()
            .require(&model.options.required_operations)?;
        self.agent.model = model.id;
        self.agent.model_options = Box::new(model.options);
        Ok(BuiltAgent {
            agent: self.agent,
            provider: model.provider,
            tools: self.tools,
        })
    }
}

#[derive(Clone)]
pub struct BuiltAgent {
    pub(crate) agent: Agent,
    pub(crate) provider: Arc<dyn ModelProvider>,
    pub(crate) tools: Vec<Arc<dyn Tool>>,
}
impl BuiltAgent {
    pub fn registration(self) -> AgentRegistration<'static> {
        AgentRegistration::owned(
            self.agent.name.clone(),
            self.agent,
            self.provider,
            self.tools,
        )
    }
    /// Preserve custom #[agent] handlers alongside fluent configuration.
    pub fn into_options(self) -> AgentOptions {
        AgentOptions {
            instructions: self.agent.instructions,
            model: self.agent.model,
            provider: self.provider,
            tools: self.tools,
            max_model_calls: self.agent.max_model_calls,
            model_options: *self.agent.model_options,
            policy: self.agent.policy,
        }
    }
    pub async fn prompt(&self, input: impl Into<String>) -> Result<String> {
        self.prompt_with_control(input, ExecutionControl::default())
            .await
    }
    pub async fn prompt_with_control(
        &self,
        input: impl Into<String>,
        control: ExecutionControl,
    ) -> Result<String> {
        self.turn(
            TurnInput::new(input).with_control(control),
            TurnLimits::default(),
        )
        .await?
        .result
    }
    /// Execution errors are part of the outcome. Scheduling and binding errors are outer errors.
    pub async fn turn(&self, input: TurnInput, limits: TurnLimits) -> Result<TurnOutcome> {
        if !matches!(self.agent.policy.strategy, AgentStrategy::DefaultLoop) {
            return Err(Error(
                "routing and workflow strategies require an application".into(),
            ));
        }
        let this = self.clone();
        blocking(move || {
            let tools: Vec<_> = this.tools.iter().map(Arc::as_ref).collect();
            Ok(AgentLoop::new(&this.agent, this.provider.as_ref(), &tools).turn(input, limits))
        })
        .await
    }
    pub fn chat(&self) -> Result<Chat<MemoryRunStore>> {
        if self.agent.policy.long_term.is_some() {
            return Err(Error(
                "long-term chat requires a host with a memory backend and verified caller".into(),
            ));
        }
        let mut local = self.clone();
        local.agent.policy.surfaces.clear();
        local.agent.policy.optional_surfaces.clear();
        let name = local.agent.name.clone();
        ApplicationBuilder::new("local").agent(local).build()?.chat(
            &name,
            VerifiedCaller::new("local")?,
            "local",
        )
    }
}
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::runtime::Handle::try_current()
        .map_err(|_| Error("prompt requires a Tokio runtime".into()))?
        .spawn_blocking(f)
        .await
        .map_err(|_| Error("agent worker failed".into()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_configuration_is_explicit_and_safe() -> Result<()> {
        let name = "AGENT360_TEST_ABSENT_CREDENTIAL_93210";
        assert_eq!(
            setting(name).unwrap_err().0,
            format!("set {name} before selecting this provider")
        );
        let secret = "private-test-value\n";
        let err = ApiKey::new(secret).err().unwrap();
        assert!(!format!("{err:?} {err}").contains("private-test-value"));
        let key = || ApiKey::new("fixture-key");
        for model in [
            Gemini::new(key()?)?.model("gemini"),
            OpenAI::new(key()?)?.model("openai"),
            Anthropic::new(key()?)?.model("anthropic"),
            Bedrock::new("us-east-1", key()?)?.model("bedrock"),
        ] {
            AgentBuilder::new("agent").model(model).build()?;
        }
        Ok(())
    }
}
