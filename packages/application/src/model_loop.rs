//! Agent360-owned bounded model/tool loop; no persistence or recovery claims.
use crate::{TurnFinishReason, TurnInput, TurnLimits, TurnOutcome};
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
    pub fn turn(&self, input: TurnInput, limits: TurnLimits) -> TurnOutcome {
        let invocation = agent360_core::Invocation {
            control: Some(input.control),
            ..Default::default()
        };
        run_turn(
            self,
            &input.text,
            &invocation,
            limits,
            input.output_schema.as_ref(),
            None,
        )
    }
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
    execute_report_in(agent, provider, tools, input, invocation, None)
}

pub(crate) fn execute_report_in(
    agent: &Agent,
    provider: &dyn ModelProvider,
    tools: &[&dyn Tool],
    input: &str,
    invocation: &agent360_core::Invocation,
    host: Option<&dyn agent360_core::StepHost>,
) -> agent360_core::ExecutionReport {
    let outcome = run_turn(
        &AgentLoop::new(agent, provider, tools),
        input,
        invocation,
        TurnLimits::default(),
        invocation.requested_result.as_ref(),
        host,
    );
    agent360_core::ExecutionReport {
        result: outcome.result,
        tools: outcome.tools,
    }
}

fn run_turn(
    binding: &AgentLoop<'_>,
    input: &str,
    invocation: &agent360_core::Invocation,
    limits: TurnLimits,
    output_schema: Option<&serde_json::Value>,
    host: Option<&dyn agent360_core::StepHost>,
) -> TurnOutcome {
    use agent360_core::{AgentPhase, AgentProgress, StopReason, telemetry};
    let AgentLoop {
        agent,
        provider,
        tools,
    } = *binding;
    let limits = agent.policy.execution.limits.intersect(limits);
    let mut scoped = invocation.clone();
    scoped.deadline_unix_ms = [
        limits.deadline_unix_ms,
        invocation.deadline_unix_ms,
        invocation.control.as_ref().and_then(|c| c.deadline_unix_ms),
    ]
    .into_iter()
    .flatten()
    .min();
    if let Some(deadline) = scoped.deadline_unix_ms {
        scoped
            .control
            .get_or_insert_with(Default::default)
            .deadline_unix_ms = Some(deadline);
    }
    let invocation = &scoped;
    let configured;
    let agent = if let Some(settings) = &invocation.model_override {
        let mut resolved = agent.clone();
        resolved.instructions.clone_from(&settings.text);
        resolved.model.clone_from(&settings.model);
        if let Some(options) = &settings.options {
            resolved.model_options.as_mut().clone_from(options);
        }
        if !settings.output_schema.is_null() {
            resolved.instructions.push_str(&format!(
                "\nReturn only a JSON value matching this output schema, without code fences: {}",
                settings.output_schema
            ));
        }
        resolved.max_model_calls = settings.calls.min(agent.max_model_calls);
        configured = resolved;
        &configured
    } else {
        agent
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
    let mut model_calls = 0;
    let mut model_finish_reason = None;
    let mut finish_reason = TurnFinishReason::Failed;
    let mut remaining = limits.max_calls.unwrap_or(usize::MAX);
    let mut remaining_tools = limits.max_tool_calls.unwrap_or(usize::MAX);
    let result = (|| {
        invocation.check_control()?;
        let processors = &agent.policy.execution.processors;
        let process_text = |stage, text: String| -> Result<String> {
            let mut value = serde_json::Value::String(text);
            processors.process(stage, &agent.model, None, &mut value, invocation)?;
            let serde_json::Value::String(text) = value else {
                return Err(Error("invalid processor frame".into()));
            };
            Ok(text)
        };
        let input = process_text(crate::Stage::Input, input.to_owned())?;
        let mut instructions = agent.instructions.clone();
        let validator = if let Some(schema) = output_schema {
            let validator = crate::agent_schema::compile("output", schema)?;
            instructions.push_str(&format!("\nReturn only a JSON value matching this output schema, without code fences: {schema}"));
            Some(validator)
        } else {
            None
        };
        let instructions = process_text(crate::Stage::Context, instructions)?;
        let derived = crate::knowledge::effective_tools(agent, invocation, host);
        let mut tools = tools.to_vec();
        tools.extend(derived.iter().map(|t| t.as_ref()));
        let mut registry = crate::ToolRegistry::new(agent, &tools, invocation)?;
        let mut messages = vec![Message::text(Role::System, instructions)];
        for item in &invocation.history {
            messages.push(Message::text(
                item.role,
                process_text(crate::Stage::Input, item.text_content())?,
            ));
        }
        messages.push(Message::text(Role::User, input));
        let prompt_index = messages.len() - 1;
        let mut request = ModelRequest::new(&agent.model, messages);
        request.tools = registry.definitions();
        request.control = invocation.control.clone();
        if let Some(attempt) = &invocation.model_attempt {
            request
                .control
                .get_or_insert_with(Default::default)
                .track_model(attempt.clone());
        }
        request.options = (*agent.model_options).clone();
        if invocation.requested_result.is_some() {
            request
                .options
                .required_operations
                .push(agent360_core::ModelOperation::StructuredOutput);
        }
        let models = agent
            .max_model_calls
            .min(limits.max_model_calls.unwrap_or(usize::MAX));
        for turn in 0..models {
            invocation.check_control()?;
            if remaining == 0 {
                break;
            }
            // Apply the model gate to the effective user message before each request.
            if !processors.is_empty()
                && let ContentBlock::Text { text } = &mut request.messages[prompt_index].content[0]
            {
                *text = process_text(crate::Stage::Model, std::mem::take(text))?;
            }
            emit(
                if turn == 0 {
                    AgentPhase::ModelStarted
                } else {
                    AgentPhase::PreparingResponse
                },
                None,
            );
            invocation.check_control()?;
            remaining -= 1;
            model_calls += 1;
            let durable = host.filter(|_| {
                invocation.durable
                    && (invocation.model_attempt.is_some()
                        || tools.iter().any(|t| t.binding().is_some()))
            });
            let key = if durable.is_some() {
                crate::git::digest(&(&agent.name, turn, &request))?
            } else {
                String::new()
            };
            let prior = durable
                .map(|h| h.tool_plan(invocation, &key, None))
                .transpose()?
                .flatten();
            let replay = prior.is_some();
            let mut response = if let Some(saved) = prior {
                if let Some(attempt) = &invocation.model_attempt {
                    attempt.mark_dispatched();
                }
                saved
            } else {
                telemetry::observe_model(telemetry::MODEL, |_| {
                    let result = provider.complete_checked(&request)?;
                    model_finish_reason = Some(result.finish_reason);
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
                    } => Some(crate::ToolCall {
                        id: id.clone(),
                        name: name.clone(),
                        arguments: arguments.clone(),
                    }),
                    _ => None,
                })
                .collect();
            if calls.is_empty() {
                let text = process_text(crate::Stage::Output, response.final_text()?)?;
                if let Some(validator) = &validator
                    && !serde_json::from_str(&text).is_ok_and(|value| validator.is_valid(&value))
                {
                    finish_reason = TurnFinishReason::InvalidOutput;
                    return Err(Error("agent output does not match schema".into()));
                }
                return Ok(text);
            }
            // Reserve the entire batch before the first effect.
            if calls.len() > remaining.min(remaining_tools) {
                finish_reason = TurnFinishReason::BudgetExhausted;
                execution.reason(telemetry::Reason::CallLimit);
                return Err(Error("tool batch exceeds turn call budget".into()));
            }
            remaining -= calls.len();
            remaining_tools -= calls.len();
            let checked = registry.authorize_batch(calls)?;
            if !replay && let Some(host) = durable {
                host.tool_plan(invocation, &key, Some(&response))?;
            }
            if let Some(host) = host
                && invocation.service_revision.is_some()
            {
                // Preflight the whole selected batch before any external effect.
                let mut ready = true;
                for call in &checked {
                    let mut selected = invocation.clone();
                    let name = &call.request().call.name;
                    selected
                        .placement_path
                        .push(format!("agent/{}/{name}", agent.name));
                    ready &= host.services_ready(&selected)?;
                    selected.placement_path.push(format!("tool/{name}/{name}"));
                    ready &= host.services_ready(&selected)?;
                }
                if !ready {
                    invocation
                        .waiting_connection
                        .store(true, std::sync::atomic::Ordering::Release);
                    return Err(Error("waiting for connection".into()));
                }
            }
            // Carry only approved, processed arguments into subsequent model requests.
            let arguments = response.content.iter_mut().filter_map(|block| match block {
                ContentBlock::ToolCall { arguments, .. } => Some(arguments),
                _ => None,
            });
            for (args, call) in arguments.zip(&checked) {
                args.clone_from(&call.request().call.arguments);
            }
            request.messages.push(response.assistant_message());
            for call in checked {
                let name = &call.request().call.name;
                invocation.check_control()?;
                emit(AgentPhase::ToolStarted, Some(name));
                invocation.check_control()?;
                let mut signal = execution.child(telemetry::TOOL);
                let _scope = signal.enter_context();
                let receipt = crate::ToolRegistry::invoke_in(call, host)
                    .inspect_err(|_| signal.reason(telemetry::Reason::Forbidden))?;
                if invocation
                    .waiting_child
                    .lock()
                    .map_err(|_| Error("call interrupted".into()))?
                    .is_some()
                {
                    return Err(Error("waiting for authorized child".into()));
                }
                let crate::ToolCall {
                    id,
                    name,
                    arguments,
                } = receipt.request.call;
                let result = receipt.result;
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
                if !agent
                    .policy
                    .execution
                    .facts
                    .as_ref()
                    .is_some_and(|p| p.contains(&name))
                {
                    history.push(agent360_core::ToolExchange {
                        call_id: id.clone(),
                        tool: name.clone(),
                        arguments,
                        result: result.as_ref().ok().cloned(),
                        error: result.as_ref().err().map(ToString::to_string),
                    });
                }
                let output = result?;
                invocation.check_control()?;
                signal.success();
                request
                    .messages
                    .push(Message::tool_result(id, name, output));
            }
        }
        finish_reason = TurnFinishReason::BudgetExhausted;
        execution.reason(telemetry::Reason::CallLimit);
        Err(Error(
            if remaining == 0 {
                "turn call limit reached"
            } else {
                "model call limit reached"
            }
            .into(),
        ))
    })();
    let result = match invocation.check_control() {
        Err(error) => Err(error),
        Ok(()) => result,
    };
    let phase = match result.as_ref().err().and_then(StopReason::from_error) {
        Some(StopReason::Cancelled) => {
            finish_reason = TurnFinishReason::Cancelled;
            AgentPhase::Cancelled
        }
        Some(StopReason::DeadlineExceeded) => {
            finish_reason = TurnFinishReason::DeadlineExceeded;
            AgentPhase::DeadlineExceeded
        }
        None if result.is_ok() => {
            execution.success();
            finish_reason = TurnFinishReason::Completed;
            AgentPhase::Completed
        }
        None => AgentPhase::Failed,
    };
    emit(phase, None);
    TurnOutcome {
        result,
        tools: history,
        model_calls,
        model_finish_reason,
        finish_reason,
    }
}
