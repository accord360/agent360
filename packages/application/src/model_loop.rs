//! Agent360-owned bounded model/tool loop; no persistence or recovery claims.
use agent360_core::{
    Error, Executor, Message, ModelProvider, ModelRequest, ModelResponse, Result, Role, Tool,
};

#[derive(Debug, Clone)]
pub struct Agent {
    pub name: String,
    /// Optional user-facing metadata for integrations.
    pub description: Option<String>,
    pub instructions: String,
    pub model: String,
    pub max_model_calls: usize,
    pub policy: crate::AgentPolicy,
}
impl Agent {
    pub fn new(
        name: impl Into<String>,
        instructions: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description: None,
            instructions: instructions.into(),
            model: model.into(),
            max_model_calls: 8,
            policy: crate::AgentPolicy::default(),
        }
    }
    pub fn with_policy(mut self, policy: crate::AgentPolicy) -> Self {
        self.policy = policy;
        self
    }
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// Binds the default agent policy and execution resources to the core seam.
pub struct AgentLoop<'a> {
    agent: &'a Agent,
    provider: &'a dyn ModelProvider,
    tools: &'a [&'a dyn Tool],
}
impl<'a> AgentLoop<'a> {
    pub fn new(
        agent: &'a Agent,
        provider: &'a dyn ModelProvider,
        tools: &'a [&'a dyn Tool],
    ) -> Self {
        Self {
            agent,
            provider,
            tools,
        }
    }
}
impl Executor for AgentLoop<'_> {
    fn execute_with_context(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> Result<String> {
        execute_with_trace(
            self.agent,
            self.provider,
            self.tools,
            input,
            context.trace.as_ref(),
        )
    }
    fn execute_report(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> agent360_core::ExecutionReport {
        execute_report(
            self.agent,
            self.provider,
            self.tools,
            input,
            context.trace.as_ref(),
        )
    }
    fn execute(&self, input: &str) -> Result<String> {
        execute(self.agent, self.provider, self.tools, input)
    }
}

/// Runs the default loop directly, without runtime lifecycle recording.
pub fn execute(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
) -> Result<String> {
    execute_with_trace(agent, provider, tools, input, None)
}

pub fn execute_with_trace(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
    context: Option<&agent360_core::telemetry::TraceContext>,
) -> Result<String> {
    execute_report(agent, provider, tools, input, context).result
}

pub fn execute_report(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
    context: Option<&agent360_core::telemetry::TraceContext>,
) -> agent360_core::ExecutionReport {
    use agent360_core::telemetry;
    let mut execution = context
        .map(|c| telemetry::Operation::continue_from(telemetry::AGENT, c))
        .unwrap_or_else(|| telemetry::Operation::start(telemetry::AGENT));
    let _context = execution.enter_context();
    let mut history = vec![];
    let result = (|| {
        let definitions: Vec<_> = tools.iter().map(|tool| tool.definition()).collect();
        for (index, definition) in definitions.iter().enumerate() {
            if definitions[..index]
                .iter()
                .any(|other| other.name == definition.name)
            {
                return Err(Error(format!("duplicate tool: {}", definition.name)));
            }
        }
        let mut request = ModelRequest {
            model: agent.model.clone(),
            messages: vec![
                Message {
                    role: Role::System,
                    content: agent.instructions.clone(),
                    tool_name: None,
                },
                Message {
                    role: Role::User,
                    content: input.into(),
                    tool_name: None,
                },
            ],
            tools: definitions,
            extensions: Default::default(),
        };
        for _ in 0..agent.max_model_calls {
            let response = {
                let mut signal = execution.child(telemetry::MODEL);
                let result = provider.complete(&request)?;
                signal.success();
                result
            };
            match response {
                ModelResponse::Text { text } => {
                    execution.success();
                    return Ok(text);
                }
                ModelResponse::ToolCall { name, arguments } => {
                    let index = request
                        .tools
                        .iter()
                        .position(|tool| tool.name == name)
                        .ok_or_else(|| Error(format!("unknown tool: {name}")))?;
                    request.messages.push(Message {
                        role: Role::Assistant,
                        content: arguments.to_string(),
                        tool_name: Some(name.clone()),
                    });
                    let output = {
                        let mut signal = execution.child(telemetry::TOOL);
                        let result = tools[index].invoke(arguments.clone());
                        history.push(agent360_core::ToolExchange {
                            call_id: format!("call-{}", history.len() + 1),
                            tool: name.clone(),
                            arguments,
                            result: result.as_ref().ok().cloned(),
                            error: result.as_ref().err().map(ToString::to_string),
                        });
                        let output = result?;
                        signal.success();
                        output
                    };
                    request.messages.push(Message {
                        role: Role::Tool,
                        content: output.to_string(),
                        tool_name: Some(name),
                    });
                }
            }
        }
        Err(Error("model call limit reached".into()))
    })();
    agent360_core::ExecutionReport {
        result,
        tools: history,
    }
}
