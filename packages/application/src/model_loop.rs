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
    observer: Option<&'a (dyn Fn(&str) + Send + Sync)>,
}
impl<'a> AgentLoop<'a> {
    /// Only provisional text is observable. With processors the full response is buffered.
    pub fn observe_text(mut self, observer: &'a (dyn Fn(&str) + Send + Sync)) -> Self {
        self.observer = Some(observer);
        self
    }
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
            observer: None,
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
        observer,
    } = *binding;
    let limits = agent
        .policy
        .execution
        .limits
        .intersect(limits)
        .intersect(invocation.network_limits);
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
    let check_run = || match host {
        Some(host) => host.check_run_control(invocation),
        None => invocation.check_control(),
    };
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
    let hooks = &agent.policy.execution.hooks;
    let mut hook_state = vec![serde_json::Value::Null; hooks.prompts.len()];
    let emit = |phase: AgentPhase, tool: Option<&str>| {
        hooks.emit(crate::TurnEvent::Phase(phase, tool));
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
    execution.identify(&invocation.run_id, &[&agent.name]);
    let _context = execution.enter_context();
    let mut history = vec![];
    let mut views = Vec::new();
    let mut iterations = Vec::new();
    let mut model_calls = 0;
    let mut model_finish_reason = None;
    let mut finish_reason = TurnFinishReason::Failed;
    let mut remaining = limits.max_calls.unwrap_or(usize::MAX);
    let mut remaining_tools = limits.max_tool_calls.unwrap_or(usize::MAX);
    let result = (|| {
        check_run()?;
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
        if let Some(slot) = &invocation.accepted_input {
            let current = if invocation.selected_context_envelope {
                serde_json::from_str::<serde_json::Value>(&input)
                    .ok()
                    .and_then(|v| v.get("current")?.as_str().map(str::to_owned))
            } else {
                Some(input.clone())
            };
            if let Some(current) = current {
                let _ = slot.set(current);
            }
        }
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
        let accepted_prompt = input.clone();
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
        if let Some(schema) = output_schema
            && request
                .options
                .required_operations
                .contains(&agent360_core::ModelOperation::StructuredOutput)
        {
            request.extensions = serde_json::json!({"output_schema":schema});
        }
        let models = agent
            .max_model_calls
            .min(limits.max_model_calls.unwrap_or(usize::MAX));
        for turn in 0..models {
            check_run()?;
            if remaining == 0 || model_calls >= models {
                break;
            }
            // Start each request from the accepted input, excluding transient edits.
            request.messages[prompt_index] = Message::text(Role::User, accepted_prompt.clone());
            for (hook, state) in hooks.prompts.iter().zip(&mut hook_state) {
                let prompt = hook(turn, &request.messages[prompt_index].text_content(), state)?;
                request.messages[prompt_index] = Message::text(Role::User, prompt);
            }
            // Apply the model gate to the effective user message before each request.
            if !processors.is_empty()
                && let ContentBlock::Text { text } = &mut request.messages[prompt_index].content[0]
            {
                *text = process_text(crate::Stage::Model, std::mem::take(text))?;
            }
            let cache = if let Some(cache) = &hooks.cache
                && tools.is_empty()
                && turn == 0
                && !invocation.durable
                && output_schema.is_none()
                && invocation.model_override.is_none()
                && !invocation.shared_reply
                && (host.is_none() || !invocation.caller.is_empty())
            {
                let key = crate::git::digest(&(
                    &invocation.application,
                    &invocation.caller,
                    &invocation.user_id,
                    &invocation.conversation,
                    &invocation.reply_surface,
                    &invocation.reply_thread,
                    &invocation.release_pin,
                    invocation.config_generation,
                    &agent.name,
                    provider.descriptor().id,
                    &request,
                ))?;
                if let Some(saved) = cache.get(&key) {
                    iterations.push(agent360_core::ModelIteration {
                        model: request.model.clone(),
                        cached: true,
                        responded: true,
                        ..Default::default()
                    });
                    check_run()?;
                    let text = process_text(crate::Stage::Output, saved)?;
                    check_run()?;
                    if let Some(send) = observer {
                        send(&text);
                    }
                    return Ok(text);
                }
                Some((cache, key))
            } else {
                None
            };
            emit(
                if turn == 0 {
                    AgentPhase::ModelStarted
                } else {
                    AgentPhase::PreparingResponse
                },
                None,
            );
            check_run()?;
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
                .map(|h| h.metered_tool_plan(invocation, &key, None))
                .transpose()?
                .flatten();
            let replay = prior.is_some();
            let live = observer.filter(|_| {
                processors.is_empty()
                    && provider.streaming().is_some()
                    && provider
                        .capabilities(&request.model)
                        .require(&[agent360_core::ModelOperation::Streaming])
                        .is_ok()
            });
            iterations.push(agent360_core::ModelIteration {
                model: request.model.clone(),
                replayed: replay,
                ..Default::default()
            });
            let turn = iterations.len();
            let iteration = iterations.last_mut().expect("iteration just started");
            let mut cost = 1;
            let mut response = if let Some((saved, attempts)) = prior {
                let extra = attempts
                    .checked_sub(1)
                    .ok_or_else(|| Error("invalid retry count".into()))?;
                if extra > remaining || extra > models - model_calls {
                    return Err(Error("saved call exceeds turn budget".into()));
                }
                remaining -= extra;
                model_calls += extra;
                if let Some(attempt) = &invocation.model_attempt {
                    attempt.mark_dispatched();
                }
                saved
            } else {
                let mut outbound = request.clone();
                let mut retries = 0;
                loop {
                    let mut visible = false;
                    let started = std::time::Instant::now();
                    iteration.attempts += 1;
                    iteration.model.clone_from(&outbound.model);
                    let attempt = telemetry::observe_model(telemetry::MODEL, |signal| {
                        signal.activity(
                            &invocation.run_id,
                            telemetry::Activity {
                                turn: Some(turn),
                                attempt: Some(iteration.attempts),
                                ..Default::default()
                            },
                        );
                        signal.identify(
                            &invocation.run_id,
                            &outbound.model.split('/').collect::<Vec<_>>(),
                        );
                        iteration.span_ids.push(signal.context().span_id);
                        let result = if let Some(send) = live {
                            agent360_core::stream_checked(provider, &outbound, |delta| {
                                if let agent360_core::ModelDelta::Text(text) = delta {
                                    visible = true;
                                    send(text)
                                }
                            })?
                        } else {
                            provider.complete_checked(&outbound)?
                        };
                        model_finish_reason = Some(result.finish_reason);
                        check_run()?;
                        result.validate(provider.descriptor().id)?;
                        Ok(result)
                    });
                    iteration.model_ms += started.elapsed().as_millis() as u64;
                    match attempt {
                        Ok(value) => break value,
                        Err(error) => {
                            check_run()?;
                            if visible
                                || remaining == 0
                                || model_calls >= models
                                || !agent.policy.execution.errors.repair(
                                    &error,
                                    retries,
                                    &mut outbound,
                                    invocation.history.len(),
                                    &agent.policy.studio_models,
                                )
                            {
                                return Err(error.into());
                            }
                            check_run()?;
                            if request.model != outbound.model {
                                provider
                                    .capabilities(&outbound.model)
                                    .require(&outbound.options.required_operations)?;
                                provider.validate_options(
                                    &outbound.model,
                                    &outbound.options,
                                    !outbound.tools.is_empty(),
                                )?;
                            }
                            cost += 1;
                            retries += 1;
                            remaining -= 1;
                            model_calls += 1;
                        }
                    }
                }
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
            iteration.responded = true;
            iteration.requested = calls.len();
            if calls.is_empty() {
                let text = process_text(crate::Stage::Output, response.final_text()?)?;
                if let Some(validator) = &validator
                    && !serde_json::from_str(&text).is_ok_and(|value| validator.is_valid(&value))
                {
                    finish_reason = TurnFinishReason::InvalidOutput;
                    return Err(Error("agent output does not match schema".into()));
                }
                check_run()?;
                if let Some((cache, key)) = cache
                    && cost == 1
                {
                    cache.put(key, &text);
                }
                if live.is_none()
                    && let Some(send) = observer
                {
                    send(&text)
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
            let nested: usize = checked.iter().map(|c| c.nested_calls()).sum();
            if nested > remaining.min(remaining_tools) {
                finish_reason = TurnFinishReason::BudgetExhausted;
                return Err(Error("program exceeds turn call budget".into()));
            }
            remaining -= nested;
            remaining_tools -= nested;
            if !replay && let Some(host) = durable {
                host.metered_tool_plan(invocation, &key, Some((&response, cost)))?;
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
            if let Some(host) = durable {
                crate::ToolRegistry::prepare_questions(&checked, host)?;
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
                check_run()?;
                emit(AgentPhase::ToolStarted, Some(name));
                check_run()?;
                let mut signal = execution.child(telemetry::TOOL);
                signal.activity(
                    &invocation.run_id,
                    telemetry::Activity {
                        turn: Some(turn),
                        call: Some(iteration.tools.len() + 1),
                        tool: telemetry::tool_label(name).map(str::to_owned),
                        ..Default::default()
                    },
                );
                let _scope = signal.enter_context();
                let tool = name.clone();
                let started = std::time::Instant::now();
                let receipt = crate::ToolRegistry::invoke_in(call, host);
                iteration.tools.push(agent360_core::ToolActivity {
                    span_id: Some(signal.context().span_id),
                    name: tool,
                    succeeded: receipt.as_ref().is_ok_and(|r| r.result.is_ok()),
                    duration_ms: started.elapsed().as_millis() as u64,
                });
                let receipt =
                    receipt.inspect_err(|_| signal.reason(telemetry::Reason::Forbidden))?;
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
                        span_id: Some(signal.context().span_id),
                        call_id: id.clone(),
                        tool: name.clone(),
                        arguments,
                        result: result.as_ref().ok().cloned(),
                        error: result.as_ref().err().map(ToString::to_string),
                    });
                }
                let mut output = result?;
                if let Some(project) = hooks.views.get(&name) {
                    let mut view = project(&output)?;
                    processors.process(
                        crate::Stage::ToolResult,
                        &agent.model,
                        Some(&name),
                        &mut view,
                        invocation,
                    )?;
                    if view.to_string().len() > 65536 {
                        return Err(Error("tool view exceeds 64 KiB".into()));
                    }
                    views.push((name.clone(), id.clone(), view));
                }
                if let Some(project) = hooks.projections.get(&name) {
                    output = project(&output)?;
                    processors.process(
                        crate::Stage::ToolResult,
                        &agent.model,
                        Some(&name),
                        &mut output,
                        invocation,
                    )?;
                }
                check_run()?;
                signal.success();
                request
                    .messages
                    .push(Message::tool_result(id, name, output));
            }
            hooks.emit(crate::TurnEvent::Step {
                model_calls,
                tool_calls: history.len(),
            });
            check_run()?;
            if let Some(stop) = &hooks.stop
                && let Some(answer) = stop(model_calls, &history)?
            {
                let text = process_text(crate::Stage::Output, answer)?;
                if let Some(validator) = &validator
                    && !serde_json::from_str(&text).is_ok_and(|v| validator.is_valid(&v))
                {
                    finish_reason = TurnFinishReason::InvalidOutput;
                    return Err(Error("agent output does not match schema".into()));
                }
                if let Some(send) = observer {
                    send(&text);
                }
                return Ok(text);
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
    let result = match check_run() {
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
            for (tool, call_id, value) in &views {
                hooks.emit(crate::TurnEvent::ToolView {
                    caller: &invocation.caller,
                    run: &invocation.run_id,
                    tool,
                    call_id,
                    value,
                });
            }
            execution.success();
            finish_reason = TurnFinishReason::Completed;
            AgentPhase::Completed
        }
        None => AgentPhase::Failed,
    };
    if let Some(records) = &invocation.agent_loops
        && let Ok(mut records) = records.lock()
    {
        records.push(agent360_core::AgentLoopRecord {
            agent: invocation
                .loop_agent
                .clone()
                .unwrap_or_else(|| agent.name.clone()),
            finish: finish_reason,
            iterations,
        });
    }
    emit(phase, None);
    hooks.emit(crate::TurnEvent::Finish {
        reason: finish_reason,
        model_calls,
        tool_calls: history.len(),
    });
    TurnOutcome {
        result,
        tools: history,
        model_calls,
        model_finish_reason,
        finish_reason,
    }
}
