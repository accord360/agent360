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
    agent: &'a Agent,
    context: &'a Invocation,
}
impl AuthorizedCall<'_> {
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
            signal.success();
            checked.push(AuthorizedCall {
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
    pub fn invoke(call: AuthorizedCall<'_>) -> Result<ToolReceipt> {
        Self::invoke_in(call, None)
    }
    pub(crate) fn invoke_in(
        call: AuthorizedCall<'_>,
        host: Option<&dyn agent360_core::StepHost>,
    ) -> Result<ToolReceipt> {
        let AuthorizedCall {
            request,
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
        let result = match host {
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
