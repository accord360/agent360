//! Tools derived from one selected memory and one private, verified chat placement.
use super::*;
use crate::{
    Agent, Application, GraphRun, Operation, Tool, ToolDefinition, ToolRequest, VerifiedCaller,
};
use agent360_core::{Invocation, RunStatus, RunStore, StepHost};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct FactPolicy {
    pub memory: String,
    pub scoped: bool,
    pub read: bool,
    pub write: bool,
    pub max_entries: usize,
    pub working: WorkingPolicy,
    pub validate: fn(&Value) -> bool,
}
impl FactPolicy {
    pub fn check(&self) -> Result<()> {
        if !self.scoped
            || !bounded(&self.memory, 128)
            || !self.read && !self.write
            || !(1..=1024).contains(&self.max_entries)
            || self.working.semantic.is_some() && !self.read
        {
            return Err(invalid());
        }
        self.working.validate()
    }
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.read
            .then_some("recall")
            .into_iter()
            .chain(self.write.then_some("store"))
    }
    pub fn contains(&self, name: &str) -> bool {
        self.names().any(|n| n == name)
    }
    pub fn descriptor(&self) -> Value {
        json!({"memory":self.memory,"source":"AgentMemory","scope":"project_user_agent_thread",
            "tools":self.names().collect::<Vec<_>>(),"requires_authorization":true,
            "retention_seconds":self.working.retention_seconds,"max_entries":self.max_entries,
            "schema":self.working.schema,"semantic":self.working.semantic.as_ref().map(|s|(s.dimension,s.limit))})
    }
    fn validate_fact(&self, value: &Value) -> Result<()> {
        if !bounded(&value.to_string(), 4096)
            || !(self.validate)(value)
            || !jsonschema::validator_for(&self.working.schema)
                .map_err(|_| invalid())?
                .is_valid(value)
        {
            return Err(invalid());
        }
        Ok(())
    }
}

struct Derived<'a>(&'a FactPolicy, &'static str);
impl Tool for Derived<'_> {
    fn definition(&self) -> ToolDefinition {
        let mut schema = json!({"type":"object","properties":{"id":{"type":"string","minLength":1,"maxLength":128}},
            "required":["id"],"additionalProperties":false});
        let description = if self.1 == "store" {
            schema["properties"]["fact"] = self.0.working.schema.clone();
            schema["required"] = json!(["id", "fact"]);
            "Propose one new private fact. Saved only after a successful reply."
        } else {
            "Read a private fact by its exact identifier in this conversation."
        };
        ToolDefinition {
            name: self.1.into(),
            description: description.into(),
            input_schema: schema,
        }
    }
    fn validate_input(&self, v: &Value) -> Result<()> {
        if !v["id"].as_str().is_some_and(|id| bounded(id, 128)) {
            return Err(invalid());
        }
        if self.1 == "store" {
            self.0.validate_fact(&v["fact"])?
        }
        Ok(())
    }
    fn invoke(&self, _: Value) -> Result<Value> {
        Err(invalid())
    }
}

pub(crate) fn effective_tools<'a>(
    agent: &'a Agent,
    ctx: &Invocation,
    host: Option<&dyn StepHost>,
) -> Vec<Box<dyn Tool + 'a>> {
    let (Some(policy), Some(host)) = (&agent.policy.execution.facts, host) else {
        return vec![];
    };
    policy
        .names()
        .filter(|name| host.allows_fact_tool(ctx, &agent.name, name))
        .map(|name| Box::new(Derived(policy, name)) as Box<dyn Tool>)
        .collect()
}

#[derive(Serialize, Deserialize)]
pub(super) struct Pending {
    run: String,
    step: String,
    call: String,
    id: String,
    agent: String,
    signature: String,
    value: Value,
    expires: u64,
    attempt: u32,
    turn: String,
}
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn check_fact_tool(
        &self,
        ctx: &Invocation,
        agent: &str,
        tool: &str,
        id: Option<&str>,
    ) -> Result<&FactPolicy> {
        let policy = self.policy(agent).ok_or_else(invalid)?;
        let facts = policy.execution.facts.as_ref().ok_or_else(invalid)?;
        if !facts.contains(tool)
            || !policy.execution.tools.allows(tool)
            || self.authorizer.is_none()
            || self.memory.is_none()
            || !ctx.durable
            || ctx.step_id.is_empty()
            || ctx.addressed_agent.as_deref() != Some(agent)
            || ctx.user_id.is_none()
            || !ctx.delegation.is_empty()
            || ctx.disabled_tools.contains(tool)
            || ctx
                .model_override
                .as_ref()
                .is_some_and(|m| m.disabled.iter().any(|id| id == tool))
        {
            return Err(invalid());
        }
        self.verify_origin(ctx, false)?;
        let thread = ctx.conversation.as_ref().ok_or_else(invalid)?;
        self.authorize(
            &VerifiedCaller::new(&ctx.caller)?,
            Operation::MemoryTool {
                agent: agent.into(),
                memory: facts.memory.clone(),
                thread: thread.clone(),
                placement: ctx.step_id.clone(),
                tool: tool.into(),
                resource: id.map(str::to_owned),
            },
        )?;
        Ok(facts)
    }

    pub(crate) fn handle_fact_tool(&self, ctx: &Invocation, req: &ToolRequest) -> Result<Value> {
        let id = req.call.arguments["id"]
            .as_str()
            .filter(|s| bounded(s, 128))
            .ok_or_else(invalid)?;
        let tool = req.call.name.as_str();
        let agent = req.agent.as_str();
        let policy = self.check_fact_tool(ctx, agent, tool, Some(id))?;
        let run = self.graph_run(&ctx.run_id)?;
        self.check_saved_release(&run)?;
        if run.status != RunStatus::Running
            || ctx.caller != req.caller
            || ctx.run_id != req.run_id
            || ctx.step_id != req.step_id
            || req.conversation != ctx.conversation
            || req.application != ctx.application
            || run.context.caller != ctx.caller
            || run.context.user_id != ctx.user_id
            || run.context.conversation != ctx.conversation
            || run
                .steps
                .get(&ctx.step_id)
                .is_none_or(|s| s.status != "running")
            || !self
                .agent_definition(agent)?
                .policy
                .execution
                .tools
                .permits(req)
        {
            return Err(invalid());
        }
        let thread = ctx.conversation.as_deref().ok_or_else(invalid)?;
        let allow = |_: Access, _: &str, key: &str| {
            self.check_fact_tool(ctx, agent, tool, Some(key)).is_ok()
        };
        let memory =
            self.working_memory(agent, &VerifiedCaller::new(&ctx.caller)?, thread, &allow)?;
        if tool == "recall" {
            let value = memory.read(id)?.map(|(_, v)| v);
            if let Some(v) = &value {
                policy.validate_fact(v)?;
            }
            self.check_fact_tool(ctx, agent, tool, Some(id))?;
            return Ok(json!({"fact":value}));
        }
        let value = &req.call.arguments["fact"];
        policy.validate_fact(value)?;
        let key =
            crate::git::digest(&(&run.release, agent, &ctx.run_id, &ctx.step_id, &req.call.id))?;
        let signature = crate::git::digest(&(
            &ctx.release_pin,
            &ctx.user_id,
            &ctx.config_generation,
            &req.call.arguments,
            policy.descriptor(),
        ))?;
        let now = unix_time_ms();
        memory.knowledge.update(|state, _| {
            ctx.check_control()?;
            state.pending.retain(|_, v| v.expires > now);
            if let Some(old) = state.pending.get(&key) {
                return if old.signature == signature {
                    Ok(())
                } else {
                    Err(invalid())
                };
            }
            if state.facts.get(id).is_some_and(|f| f.expires > now)
                || state.pending.values().any(|p| p.id == id)
                || state.pending.len() + state.facts.values().filter(|f| f.expires > now).count()
                    >= policy.max_entries
            {
                return Err(invalid());
            }
            state.pending.insert(
                key,
                Pending {
                    run: ctx.run_id.clone(),
                    step: ctx.step_id.clone(),
                    call: req.call.id.clone(),
                    id: id.into(),
                    agent: agent.into(),
                    signature,
                    value: value.clone(),
                    expires: now
                        .saturating_add(policy.working.retention_seconds.saturating_mul(1000)),
                    attempt: req.attempt,
                    turn: req.turn_id.clone(),
                },
            );
            Ok(())
        })?;
        Ok(json!({"staged":true}))
    }

    pub(crate) fn finalize_facts(&self, run: &GraphRun) -> Result<()> {
        let ctx = &run.context;
        let (Some(agent), Some(thread)) = (&ctx.addressed_agent, &ctx.conversation) else {
            return Ok(());
        };
        let Some(policy) = self
            .policy(agent)
            .and_then(|p| p.execution.facts.as_ref())
            .filter(|p| p.write)
        else {
            return Ok(());
        };
        if !ctx.explicit_reply
            || ctx.shared_reply
            || !matches!(
                run.status,
                RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled
            )
        {
            return Ok(());
        }
        let caller = VerifiedCaller::new(&ctx.caller)?;
        let memory = self.working_memory(agent, &caller, thread, &|_, _, _| false)?;
        let (_, snapshot) = memory.knowledge.read()?;
        if !snapshot.pending.values().any(|p| p.run == run.id) {
            return Ok(());
        }
        // Move staged facts and consume their operation keys in the same CAS.
        // Terminal run replay cannot stage again, even after deletion or expiry.
        memory.knowledge.update(|state, revision| {
            let now = unix_time_ms();
            let mut publish = vec![];
            let mut allowed = run.status == RunStatus::Succeeded && ctx.check_control().is_ok();
            for (k, p) in state.pending.iter().filter(|(_, p)| p.run == run.id) {
                let mut live = ctx.clone();
                live.run_id = run.id.clone();
                live.step_id = p.step.clone();
                let req = ToolRequest {
                    application: ctx.application.clone(),
                    caller: ctx.caller.clone(),
                    conversation: ctx.conversation.clone(),
                    agent: agent.clone(),
                    run_id: run.id.clone(),
                    step_id: p.step.clone(),
                    attempt: p.attempt,
                    generation: ctx.config_generation,
                    turn_id: p.turn.clone(),
                    call: crate::ToolCall {
                        id: p.call.clone(),
                        name: "store".into(),
                        arguments: json!({"id":p.id,"fact":p.value}),
                    },
                };
                allowed &= p.agent == *agent
                    && p.expires > now
                    && run
                        .steps
                        .get(&p.step)
                        .is_some_and(|r| r.status == "completed")
                    && p.signature
                        == crate::git::digest(&(
                            &ctx.release_pin,
                            &ctx.user_id,
                            &ctx.config_generation,
                            &req.call.arguments,
                            policy.descriptor(),
                        ))?
                    && *k == crate::git::digest(&(&run.release, agent, &run.id, &p.step, &p.call))?
                    && self
                        .check_fact_tool(&live, agent, "store", Some(&p.id))
                        .is_ok()
                    && self
                        .agent_definition(agent)?
                        .policy
                        .execution
                        .tools
                        .permits(&req)
                    && policy.validate_fact(&p.value).is_ok()
                    && !state.facts.get(&p.id).is_some_and(|f| f.expires > now);
                publish.push(k.clone());
            }
            state.facts.retain(|_, v| v.expires > now);
            allowed &= state.facts.len() + publish.len() <= policy.max_entries;
            for key in publish {
                let p = state.pending.remove(&key).ok_or_else(invalid)?;
                if allowed {
                    state.facts.insert(
                        p.id,
                        Fact {
                            thread: thread.clone(),
                            text: p.value.to_string(),
                            expires: p.expires,
                            rev: revision,
                            derived: Default::default(),
                        },
                    );
                }
            }
            Ok(())
        })?;
        Ok(())
    }
}
