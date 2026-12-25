//! Agent360-owned bounded model/tool loop; no persistence or recovery claims.
use agent360_core::{
    ContentBlock, Error, Executor, Message, ModelProvider, ModelRequest, Result, Role, Tool,
};

#[derive(Debug, Clone)]
pub struct Agent {
    pub name: String,
    /// Optional user-facing metadata for integrations.
    pub description: Option<String>,
    pub instructions: String,
    pub model: String,
    pub max_model_calls: usize,
    pub model_options: Box<agent360_core::GenerationOptions>,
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
            model_options: Default::default(),
            policy: crate::AgentPolicy::default(),
        }
    }
    pub fn with_model_options(mut self, options: agent360_core::GenerationOptions) -> Self {
        self.model_options = Box::new(options);
        self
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
        execute_report_with_context(self.agent, self.provider, self.tools, input, context).result
    }
    fn execute_report(
        &self,
        input: &str,
        context: &agent360_core::Invocation,
    ) -> agent360_core::ExecutionReport {
        execute_report_with_context(self.agent, self.provider, self.tools, input, context)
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
    let invocation = agent360_core::Invocation {
        trace: context.cloned(),
        ..Default::default()
    };
    execute_report_with_context(agent, provider, tools, input, &invocation)
}

pub fn execute_report_with_context(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
    invocation: &agent360_core::Invocation,
) -> agent360_core::ExecutionReport {
    use agent360_core::{AgentPhase, AgentProgress, telemetry};
    let configured;
    let filtered;
    let (agent, tools) = if let Some(settings) = &invocation.model_override {
        let mut resolved = agent.clone();
        resolved.instructions.clone_from(&settings.text);
        resolved.model.clone_from(&settings.model);
        if !settings.output_schema.is_null() {
            resolved.instructions.push_str(&format!(
                "\nReturn only a JSON value matching this output schema, without code fences: {}",
                settings.output_schema
            ));
        }
        resolved.max_model_calls = settings.calls.min(agent.max_model_calls);
        configured = resolved;
        filtered = tools
            .iter()
            .copied()
            .filter(|t| !settings.disabled.contains(&t.definition().name))
            .collect::<Vec<_>>();
        (&configured, filtered.as_slice())
    } else {
        (agent, tools)
    };
    let context = invocation.trace.as_ref();
    let emit = |phase, tool: Option<&str>| {
        if let Some(sink) = &invocation.progress {
            sink.emit(AgentProgress {
                agent: agent.name.clone(),
                phase,
                tool: tool.map(str::to_owned),
            });
        }
    };
    emit(AgentPhase::Started, None);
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
        let mut request = ModelRequest::new(
            &agent.model,
            vec![
                Message::text(Role::System, &agent.instructions),
                Message::text(Role::User, input),
            ],
        );
        request.tools = definitions;
        request.control = invocation.control.clone().or_else(|| {
            invocation
                .deadline_unix_ms
                .map(|deadline| agent360_core::ExecutionControl::new(Some(deadline)))
        });
        request.options = (*agent.model_options).clone();
        let mut seen_ids = std::collections::BTreeSet::new();
        for turn in 0..agent.max_model_calls {
            invocation.check_control()?;
            emit(
                if turn == 0 {
                    AgentPhase::ModelStarted
                } else {
                    AgentPhase::PreparingResponse
                },
                None,
            );
            let response = {
                telemetry::observe_model(telemetry::MODEL, |_| {
                    let result = provider.complete_checked(&request)?;
                    invocation.check_control()?;
                    result.validate(provider.descriptor().id)?;
                    Ok(result)
                })?
            };
            let calls: Vec<_> = response
                .content
                .iter()
                .filter_map(|block| match block {
                    ContentBlock::ToolCall {
                        id,
                        name,
                        arguments,
                    } => Some((id.clone(), name.clone(), arguments.clone())),
                    _ => None,
                })
                .collect();
            if calls.is_empty() {
                let text = response.final_text()?;
                execution.success();
                return Ok(text);
            }
            // Validate the full batch before performing the first effect.
            let mut indices = Vec::new();
            for (id, name, arguments) in &calls {
                let mut check = execution.child(telemetry::TOOL_VALIDATE);
                if !seen_ids.insert(id.clone()) {
                    check.reason(telemetry::Reason::ToolDuplicate);
                    return Err(Error("duplicate tool call ID".into()));
                }
                let index = request
                    .tools
                    .iter()
                    .position(|t| t.name == *name)
                    .ok_or_else(|| {
                        check.reason(telemetry::Reason::ToolUnknown);
                        Error(format!("unknown tool: {name}"))
                    })?;
                tools[index]
                    .validate_input(arguments)
                    .inspect_err(|_| check.reason(telemetry::Reason::ToolInvalid))?;
                check.success();
                indices.push(index);
            }
            request.messages.push(response.assistant_message());
            for ((id, name, arguments), index) in calls.into_iter().zip(indices) {
                invocation.check_control()?;
                emit(AgentPhase::ToolStarted, Some(&name));
                let mut signal = execution.child(telemetry::TOOL);
                let _scope = signal.enter_context();
                let result = tools[index].invoke_with_context(arguments.clone(), invocation);
                if result.is_err() {
                    signal.reason(telemetry::Reason::ToolFailed);
                }
                emit(
                    if result.is_ok() {
                        AgentPhase::ToolSucceeded
                    } else {
                        AgentPhase::ToolFailed
                    },
                    Some(&name),
                );
                history.push(agent360_core::ToolExchange {
                    call_id: id.clone(),
                    tool: name.clone(),
                    arguments,
                    result: result.as_ref().ok().cloned(),
                    error: result.as_ref().err().map(ToString::to_string),
                });
                let output = result?;
                invocation.check_control()?;
                signal.success();
                request
                    .messages
                    .push(Message::tool_result(id, name, output));
            }
        }
        execution.reason(telemetry::Reason::CallLimit);
        Err(Error("model call limit reached".into()))
    })();
    let result = match invocation.check_control() {
        Err(error) => Err(error),
        Ok(()) => result,
    };
    emit(
        if matches!(
            result
                .as_ref()
                .err()
                .and_then(agent360_core::StopReason::from_error),
            Some(agent360_core::StopReason::Cancelled)
        ) {
            AgentPhase::Cancelled
        } else if matches!(
            result
                .as_ref()
                .err()
                .and_then(agent360_core::StopReason::from_error),
            Some(agent360_core::StopReason::DeadlineExceeded)
        ) {
            AgentPhase::DeadlineExceeded
        } else if result.is_ok() {
            AgentPhase::Completed
        } else {
            AgentPhase::Failed
        },
        None,
    );
    agent360_core::ExecutionReport {
        result,
        tools: history,
    }
}
