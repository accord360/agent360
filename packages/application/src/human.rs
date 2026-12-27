//! Durable, single-decision questions for a Call Agent step.
use crate::{
    Application, Error, GraphRun, Invocation, Operation, Result, ToolRequest, VerifiedCaller,
};
use agent360_core::{RunStatus, RunStore, StateStore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize, Clone)]
pub struct ToolQuestion {
    pub id: String,
    pub step: String,
    pub agent: String,
    pub tool: String,
    pub call_id: String,
    pub arguments: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clarification: Option<Value>,
    pub prompt: String,
    pub schema: Value,
    pub approval: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolAnswer {
    pub id: String,
    pub value: Value,
    pub reason: Option<String>,
}
fn unavailable() -> Error {
    Error("tool question unavailable".into())
}
impl<S: RunStore> Application<'_, S> {
    fn input_store(&self, id: &str) -> Result<(&dyn StateStore, String)> {
        let store = self
            .runtime
            .store()
            .state_store()
            .filter(|s| s.capabilities().persistent)
            .ok_or_else(unavailable)?;
        Ok((
            store,
            json!(["agent-question.v1", self.application_key(), id]).to_string(),
        ))
    }
    pub(crate) fn request_tool_input(
        &self,
        ctx: &Invocation,
        request: &ToolRequest,
        prompt: &str,
        schema: &Value,
        approval: bool,
    ) -> Result<Value> {
        ctx.check_control()?;
        if !ctx.durable
            || ctx.model_attempt.is_none()
            || ctx.caller.is_empty()
            || ctx.run_id.is_empty()
            || prompt.trim().is_empty()
            || prompt.len() > 1024
        {
            return Err(unavailable());
        }
        crate::agent_schema::compile("resume", schema)?;
        let (store, scope) = self.input_store(&ctx.run_id)?;
        let id = crate::git::digest(&json!([
            &scope,
            self.execution_release(&ctx.run_id, ctx)?,
            ctx.release_pin,
            ctx.placement_path,
            ctx.composition_revision,
            ctx.config_generation,
            ctx.caller,
            ctx.user_id,
            ctx.conversation,
            ctx.step_id,
            request.agent,
            request.call.id,
            request.call.name,
            request.call.arguments,
            ctx.tool_answer,
            prompt,
            schema,
            approval
        ]))?;
        let question = ToolQuestion {
            id: id.clone(),
            step: ctx.step_id.clone(),
            agent: request.agent.clone(),
            tool: request.call.name.clone(),
            call_id: request.call.id.clone(),
            arguments: request.call.arguments.clone(),
            clarification: ctx.tool_answer.clone(),
            prompt: prompt.into(),
            schema: schema.clone(),
            approval,
        };
        if let Some(row) = store.load(&scope, &id)? {
            if row.value["question"] != json!(question) {
                return Err(unavailable());
            }
            if let Some(answer) = row.value.get("answer") {
                let value = answer.get("value").ok_or_else(unavailable)?;
                crate::agent_schema::validate("resume", schema, &value.to_string())?;
                return Ok(value.clone());
            }
        } else {
            let value = json!({"question":question});
            if value.to_string().len() > 65536 {
                return Err(unavailable());
            }
            store.compare_exchange(&scope, &id, None, value)?;
        }
        ctx.waiting_input
            .store(true, std::sync::atomic::Ordering::Release);
        Err(Error("waiting for tool input".into()))
    }
    fn waiting_run(&self, run: &str, caller: &VerifiedCaller) -> Result<GraphRun> {
        let saved = self.inspect_run(run, caller)?;
        if saved.context.caller != caller.id()
            || saved.status != RunStatus::WaitingForInput
            || self.stop_pending(&saved)?
        {
            return Err(unavailable());
        }
        self.check_saved_release(&saved)?;
        self.authorize(caller, Operation::ResumeRun(run.into()))?;
        Ok(saved)
    }
    /// Return only pending runs still owned by this caller and resumable on this release.
    pub fn suspended_runs(
        &self,
        caller: &VerifiedCaller,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<String>> {
        let store = self.runtime.store().state_store().ok_or_else(unavailable)?;
        let mut ids = Vec::new();
        for (id, row) in store.list(&format!("execution:{}", self.application_key()))? {
            let Ok(saved) = serde_json::from_value::<GraphRun>(row.value) else {
                continue;
            };
            if saved.context.caller != caller.id()
                || !matches!(
                    saved.status,
                    RunStatus::WaitingForApproval | RunStatus::WaitingForInput | RunStatus::Paused
                )
            {
                continue;
            }
            let Ok(current) = self.inspect_run(&id, caller) else {
                continue;
            };
            if current.context.caller == caller.id()
                && current.status == saved.status
                && self
                    .authorize(caller, Operation::ResumeRun(id.clone()))
                    .is_ok()
                && self.check_saved_release(&current).is_ok()
                && !self.stop_pending(&current)?
            {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids.into_iter().skip(offset).take(limit.min(200)).collect())
    }
    pub fn tool_questions(&self, run: &str, caller: &VerifiedCaller) -> Result<Vec<ToolQuestion>> {
        let saved = self.waiting_run(run, caller)?;
        let (store, scope) = self.input_store(run)?;
        let mut pending = Vec::new();
        for (_, row) in store.list(&scope)? {
            if row.value.get("answer").is_none() {
                let q: ToolQuestion = serde_json::from_value(row.value["question"].clone())
                    .map_err(|_| unavailable())?;
                if saved
                    .steps
                    .get(&q.step)
                    .is_some_and(|s| s.status == "waiting_for_input")
                {
                    pending.push(q)
                }
            }
        }
        Ok(pending)
    }
    pub fn answer_tool(
        &self,
        run: &str,
        caller: &VerifiedCaller,
        answer: ToolAnswer,
    ) -> Result<GraphRun> {
        let saved = self.waiting_run(run, caller)?;
        let (store, scope) = self.input_store(run)?;
        let mut row = store.load(&scope, &answer.id)?.ok_or_else(unavailable)?;
        let q: ToolQuestion =
            serde_json::from_value(row.value["question"].clone()).map_err(|_| unavailable())?;
        if answer.id != q.id
            || row.value.get("answer").is_some()
            || !saved
                .steps
                .get(&q.step)
                .is_some_and(|s| s.status == "waiting_for_input")
            || answer.value.to_string().len() > 16384
            || answer
                .reason
                .as_ref()
                .is_some_and(|r| r.len() > 512 || !q.approval || answer.value != false)
        {
            return Err(unavailable());
        }
        crate::agent_schema::validate("resume", &q.schema, &answer.value.to_string())?;
        if q.approval {
            self.authorize(
                caller,
                Operation::Decide {
                    run: run.into(),
                    step: q.step,
                    allow: answer.value.as_bool().ok_or_else(unavailable)?,
                },
            )?;
        }
        row.value["answer"] = json!(answer);
        store.compare_exchange(&scope, &q.id, Some(row.revision), row.value)?;
        self.resume_workflow(run)
    }
}
