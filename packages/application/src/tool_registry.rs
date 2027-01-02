//! One registry per turn. Only complete, authorized batches can mint single-use calls.
use crate::{
    Agent, Error, Invocation, Result, Tool, ToolCall, ToolDefinition, ToolReceipt, ToolRequest,
};
use agent360_core::{
    ToolChoice,
    telemetry::{self, Reason},
};
use std::collections::BTreeSet;

struct Entry<'a> {
    definition: ToolDefinition,
    tool: &'a dyn Tool,
    input: jsonschema::Validator,
    output: Option<jsonschema::Validator>,
}

/// A caller cannot construct, clone, edit or rebind a checked call.
pub struct AuthorizedCall<'a> {
    request: ToolRequest,
    entry: &'a Entry<'a>,
    entries: &'a [Entry<'a>],
    program: Option<agent360_core::ToolProgram>,
    agent: &'a Agent,
    context: &'a Invocation,
}
impl AuthorizedCall<'_> {
    pub(crate) fn nested_calls(&self) -> usize {
        self.program.as_ref().map_or(0, |p| p.calls.len())
    }
    pub fn request(&self) -> &ToolRequest {
        &self.request
    }
}

pub struct ToolRegistry<'a> {
    entries: Vec<Entry<'a>>,
    agent: &'a Agent,
    context: &'a Invocation,
    turn_id: String,
    seen: BTreeSet<String>,
}

impl<'a> ToolRegistry<'a> {
    pub fn new(agent: &'a Agent, tools: &[&'a dyn Tool], context: &'a Invocation) -> Result<Self> {
        let mut entries = Vec::new();
        let mut names = BTreeSet::new();
        for &tool in tools {
            let definition = tool.definition();
            let name = &definition.name;
            if name.trim().is_empty() || !names.insert(name.clone()) {
                return Err(Error("blank or duplicate tool name".into()));
            }
            if (tool.requires_approval() && !agent.policy.execution.tools.requires_approval(name))
                || context.disabled_tools.contains(name)
                || !agent.policy.execution.tools.allows(name)
                || context
                    .model_override
                    .as_ref()
                    .is_some_and(|s| s.disabled.contains(name))
                || match &agent.model_options.tool_choice {
                    ToolChoice::None => true,
                    ToolChoice::Named(selected) => name != selected,
                    _ => false,
                }
            {
                continue;
            }
            // Schemas are registered by trusted code. The dependency has network and file resolution disabled.
            let compile = |schema: &serde_json::Value| {
                jsonschema::validator_for(schema).map_err(|_| Error("invalid tool schema".into()))
            };
            entries.push(Entry {
                input: compile(&definition.input_schema)?,
                output: tool.output_schema().as_ref().map(compile).transpose()?,
                definition,
                tool,
            });
        }
        Ok(Self {
            entries,
            agent,
            context,
            turn_id: telemetry::TraceContext::fresh().trace_id,
            seen: BTreeSet::new(),
        })
    }

    pub fn definitions(&self) -> Vec<ToolDefinition> {
        self.entries.iter().map(|e| e.definition.clone()).collect()
    }

    pub fn authorize_batch(&mut self, calls: Vec<ToolCall>) -> Result<Vec<AuthorizedCall<'_>>> {
        let mut checked = Vec::with_capacity(calls.len());
        let mut ids = BTreeSet::new();
        let context = self.context;
        let policy = &self.agent.policy.execution.tools;
        for mut call in calls {
            context.check_control()?;
            let mut signal = telemetry::Operation::start(telemetry::TOOL_VALIDATE);
            if call.id.trim().is_empty()
                || self.seen.contains(&call.id)
                || !ids.insert(call.id.clone())
            {
                signal.reason(Reason::ToolDuplicate);
                return Err(Error("blank or duplicate tool call ID".into()));
            }
            let Some(entry) = self.entries.iter().find(|e| e.definition.name == call.name) else {
                signal.reason(Reason::ToolUnknown);
                return Err(Error("tool unavailable".into()));
            };
            self.agent.policy.execution.processors.process(
                crate::Stage::Tool,
                &self.agent.model,
                Some(&call.name),
                &mut call.arguments,
                context,
            )?;
            if !call.arguments.is_object()
                || !entry.input.is_valid(&call.arguments)
                || entry.tool.validate_input(&call.arguments).is_err()
            {
                signal.reason(Reason::ToolInvalid);
                return Err(Error("invalid tool input".into()));
            }
            let request = ToolRequest {
                application: context.application.clone(),
                caller: context.caller.clone(),
                conversation: context.conversation.clone(),
                agent: self.agent.name.clone(),
                run_id: context.run_id.clone(),
                step_id: context.step_id.clone(),
                attempt: context.attempt,
                generation: context.config_generation,
                turn_id: self.turn_id.clone(),
                call,
            };
            if !policy.permits(&request) {
                signal.reason(Reason::Forbidden);
                return Err(Error("tool approval required".into()));
            }
            let program = entry.tool.program(&request.call.arguments)?;
            if let Some(p) = &program {
                let allowed = entry
                    .tool
                    .program_tools()
                    .ok_or_else(|| Error("invalid code tool".into()))?;
                if p.conditions.len() != p.calls.len()
                    || p.conditions
                        .iter()
                        .enumerate()
                        .any(|(index, c)| c.as_ref().is_some_and(|(source, _)| *source >= index))
                    || p.calls.is_empty()
                    || p.calls.len() > 16
                    || p.returns.is_empty()
                    || p.returns.len() > 16
                    || p.returns.iter().any(|i| *i >= p.calls.len())
                    || p.calls.iter().any(|(name, _)| {
                        !allowed.contains(name)
                            || !self.entries.iter().any(|e| {
                                e.definition.name == *name && e.tool.program_tools().is_none()
                            })
                    })
                {
                    return Err(Error("invalid or unauthorized tool program".into()));
                }
            }
            signal.success();
            checked.push(AuthorizedCall {
                entries: &self.entries,
                program,
                request,
                entry,
                context,
                agent: self.agent,
            });
        }
        context.check_control()?;
        self.seen.extend(ids);
        Ok(checked)
    }

    /// Recheck the live approval at the effect boundary, then consume the call.
    /// Publish sibling questions together, after saving the complete authorized plan.
    /// Ordinary effects preceding a pause still use the original ordered dispatch path.
    pub(crate) fn prepare_questions(
        calls: &[AuthorizedCall<'_>],
        host: &dyn agent360_core::StepHost,
    ) -> Result<()> {
        if calls.len() < 2
            || !calls.iter().all(|c| {
                c.context.model_attempt.is_some()
                    && (c.entry.tool.question().is_some()
                        || c.agent.policy.execution.tools.asks_caller(&c.request))
            })
        {
            return Ok(());
        }
        let mut waiting = None;
        for call in calls {
            let req = &call.request;
            let ctx = call.context;
            ctx.check_control()?;
            if host.tool_result(ctx, req, None)?.is_some() {
                continue;
            }
            let mut scoped = ctx.clone();
            scoped.tool_answer = None;
            let mut ask = || -> Result<()> {
                if let Some((prompt, schema)) = call.entry.tool.question() {
                    scoped.tool_answer = Some(host.tool_answer(ctx, req, prompt, schema, false)?);
                }
                if call.agent.policy.execution.tools.asks_caller(req)
                    && host.tool_answer(
                        &scoped,
                        req,
                        "Approve this tool call?",
                        &serde_json::json!({"type":"boolean"}),
                        true,
                    )? != true
                {
                    return Err(Error("tool declined".into()));
                }
                Ok(())
            };
            match ask() {
                Err(e) if e.0 == "waiting for tool input" => waiting = Some(e),
                Err(e) => {
                    ctx.waiting_input
                        .store(false, std::sync::atomic::Ordering::Release);
                    return Err(e);
                }
                Ok(()) => {}
            }
        }
        waiting.map_or(Ok(()), Err)
    }
    pub fn invoke(call: AuthorizedCall<'_>) -> Result<ToolReceipt> {
        Self::invoke_in(call, None)
    }
    pub(crate) fn invoke_in(
        call: AuthorizedCall<'_>,
        host: Option<&dyn agent360_core::StepHost>,
    ) -> Result<ToolReceipt> {
        let AuthorizedCall {
            request,
            entries,
            program,
            entry,
            context,
            agent,
        } = call;
        let policy = &agent.policy.execution.tools;
        context.check_control()?;
        if !policy.permits(&request) {
            return Err(Error("tool approval required".into()));
        }
        context.check_control()?;
        if agent
            .policy
            .execution
            .facts
            .as_ref()
            .is_some_and(|p| p.contains(&request.call.name))
        {
            if policy.asks_caller(&request) {
                return Err(Error("interactive memory call unavailable".into()));
            }
            let output = host
                .ok_or_else(|| Error("memory tools require a verified host".into()))?
                .invoke_fact_tool(context, &request)?;
            return Ok(ToolReceipt {
                request,
                result: Ok(output),
            });
        }
        let durable = host.filter(|_| context.durable && context.model_attempt.is_some());
        if let Some(host) = durable
            && let Some(output) = host.tool_result(context, &request, None)?
        {
            if entry
                .output
                .as_ref()
                .is_some_and(|schema| !schema.is_valid(&output))
            {
                return Err(Error("invalid stored tool output".into()));
            }
            context.check_control()?;
            return Ok(ToolReceipt {
                request,
                result: Ok(output),
            });
        }
        let mut scoped = context.clone();
        if let Some(current) = telemetry::current_context()
            && context
                .trace
                .as_ref()
                .is_some_and(|p| p.trace_id == current.trace_id)
        {
            scoped.trace = Some(current);
        }
        scoped.tool_answer = None;
        let unavailable = || Error("human input requires a durable call-agent step".into());
        if let Some((prompt, schema)) = entry.tool.question() {
            scoped.tool_answer = Some(
                durable
                    .ok_or_else(unavailable)?
                    .tool_answer(context, &request, prompt, schema, false)?,
            );
        }
        if policy.asks_caller(&request) {
            let approval = durable.ok_or_else(unavailable)?.tool_answer(
                &scoped,
                &request,
                "Approve this tool call?",
                &serde_json::json!({"type":"boolean"}),
                true,
            )?;
            if approval != serde_json::Value::Bool(true) {
                return Err(Error("tool declined".into()));
            }
        }
        let context = &scoped;
        context.check_control()?;
        let result = if let Some(program) = program {
            let mut child = context.clone();
            child.tool_answer = None;
            let key = crate::git::digest(&(
                &program.version,
                &request.call.id,
                &request.call.arguments,
                &request.call.name,
            ))?;
            if let Some(host) = durable {
                host.pin_program(context, &request, &key)?;
            }
            // Connected tools must use the exact reviewed agent/tool placement.
            // The program digest remains part of every nested call ID and receipt.
            if child.service_revision.is_none() {
                child.placement_path.push(format!("program/{key}"));
            } else if durable.is_none() {
                return Err(Error("connected programs require a durable host".into()));
            }
            if child.placement_path.len() > 32 {
                return Err(Error("unsupported program placement".into()));
            }
            let nested: Vec<_> = entries
                .iter()
                .filter(|e| e.tool.program_tools().is_none())
                .map(|e| e.tool)
                .collect();
            let mut registry = ToolRegistry::new(agent, &nested, &child)?;
            let calls = program
                .calls
                .into_iter()
                .enumerate()
                .map(|(index, (name, arguments))| ToolCall {
                    id: format!("{key}-{index}"),
                    name,
                    arguments,
                })
                .collect();
            let checked = registry.authorize_batch(calls)?;
            let mut results: Vec<serde_json::Value> = Vec::new();
            let mut bytes = 0;
            for (nested, condition) in checked.into_iter().zip(program.conditions) {
                child.check_control()?;
                if let Some((source, field)) = condition {
                    let prior = &results[source];
                    let test = field
                        .as_deref()
                        .map_or(Some(prior), |key| prior.get(key))
                        .and_then(|v| v.as_bool())
                        .ok_or_else(|| Error("program condition requires a boolean".into()))?;
                    if !test {
                        results.push(serde_json::Value::Null);
                        continue;
                    }
                }
                if let Some(host) = host {
                    host.check_run_control(&child)?;
                    if child.service_revision.is_some() {
                        let name = &nested.request().call.name;
                        let mut selected = child.clone();
                        selected
                            .placement_path
                            .push(format!("agent/{}/{name}", agent.name));
                        let ready = host.services_ready(&selected)?;
                        selected.placement_path.push(format!("tool/{name}/{name}"));
                        if !host.services_ready(&selected)? || !ready {
                            child
                                .waiting_connection
                                .store(true, std::sync::atomic::Ordering::Release);
                            return Err(Error("waiting for connection".into()));
                        }
                    }
                }
                let value = Self::invoke_in(nested, host)?.result?;
                child.check_control()?;
                bytes += value.to_string().len();
                if bytes > 65536 {
                    return Err(Error("program output limit".into()));
                }
                results.push(value);
            }
            let output = serde_json::Value::Array(
                program
                    .returns
                    .iter()
                    .map(|index| results[*index].clone())
                    .collect(),
            );
            if output.to_string().len() > 65536 {
                return Err(Error("program output limit".into()));
            }
            Ok(output)
        } else {
            match host {
                None => entry
                    .tool
                    .invoke_with_context(request.call.arguments.clone(), context),
                Some(host) => {
                    let tool = host
                        .prior_tool(context, &request.call.name)?
                        .unwrap_or(entry.tool);
                    tool.validate_input(&request.call.arguments)?;
                    let edges = tool.references();
                    let mut child = context.clone();
                    child
                        .placement_path
                        .push(format!("agent/{}/{}", request.agent, request.call.name));

                    if !edges.is_empty() {
                        let id = crate::git::digest(&(
                            &request.agent,
                            &request.call.name,
                            &request.call.id,
                            &request.call.arguments,
                        ))?;
                        child.step_id = format!("{}:call-{}", request.step_id, &id[..24]);
                    }
                    host.record_use(
                        &child,
                        &agent360_core::ComponentCall::Tool {
                            key: request.call.name.clone(),
                        },
                    )?;
                    if child.composition_revision.is_some() || child.service_revision.is_some() {
                        child
                            .placement_path
                            .push(format!("tool/{0}/{0}", request.call.name));
                    }
                    child.requested_result = None;
                    child.history.clear();
                    child.model_override = None;
                    if child.placement_path.len() > 32 {
                        return Err(Error("composition depth exceeded".into()));
                    }
                    let scoped = agent360_core::composition::RunProject::new(host, &child, &edges);
                    tool.invoke_scoped(request.call.arguments.clone(), &child, scoped)
                }
            }
        }
        .map_err(|error| {
            if !agent.policy.execution.processors.is_empty()
                && agent360_core::StopReason::from_error(&error).is_none()
            {
                Error("tool execution failed".into())
            } else {
                error
            }
        })
        .and_then(|mut value| {
            let validate = |v: &serde_json::Value| {
                if entry
                    .output
                    .as_ref()
                    .is_some_and(|schema| !schema.is_valid(v))
                {
                    return Err(Error("invalid tool output".into()));
                }
                Ok(())
            };
            validate(&value)?;
            let processors = &agent.policy.execution.processors;
            if !processors.is_empty() {
                processors.process(
                    crate::Stage::ToolResult,
                    &agent.model,
                    Some(&request.call.name),
                    &mut value,
                    context,
                )?;
                validate(&value)?;
            }
            Ok(value)
        });
        if let (Some(host), Ok(value)) = (durable, &result) {
            host.tool_result(context, &request, Some(value))?;
        }
        Ok(ToolReceipt { request, result })
    }
}
