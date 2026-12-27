use agent360_sdk::{
    Agent, ContentBlock, Invocation, ModelProvider, ModelRequest, ModelResponse, ModelResult, Tool,
    ToolDefinition, execute_report, prelude::*,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

#[derive(Default)]
struct Counter(AtomicUsize);
impl Tool for Counter {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "count".into(),
            description: "counter".into(),
            input_schema: json!({"type":"object","required":["n"],"properties":{"n":{"type":"integer","minimum":1}}}),
        }
    }
    fn output_schema(&self) -> Option<Value> {
        Some(json!({"type":"integer"}))
    }
    fn validate_input(&self, _: &Value) -> Result<()> {
        Ok(())
    }
    fn invoke(&self, value: Value) -> Result<Value> {
        self.0.fetch_add(1, SeqCst);
        Ok(if value["n"] == 9 {
            json!("invalid-private-result")
        } else {
            value["n"].clone()
        })
    }
}
struct Batch(i32);
impl ModelProvider for Batch {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        assert_eq!(r.messages.len(), 2, "unexpected result reuse");
        let mut response = ModelResponse::tool_call("fixture", "a", "count", json!({"n":1}));
        response.content.push(ContentBlock::ToolCall {
            id: "b".into(),
            name: "count".into(),
            arguments: json!({"n":self.0}),
        });
        Ok(response)
    }
}
fn approved(request: &ToolRequest) -> ToolApproval {
    ToolApproval {
        request: request.clone(),
        expires_at_ms: u64::MAX,
    }
}
fn agent(policy: ToolPolicy) -> Agent {
    let mut agent = Agent::new("helper", "help", "fixture");
    agent.policy.execution.tools = policy;
    agent
}
fn call(id: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "count".into(),
        arguments: json!({"n":1}),
    }
}

#[test]
fn changed_arguments_foreign_scope_expiry_and_bad_schema_block_the_entire_batch() {
    for fault in [
        "arguments",
        "caller",
        "agent",
        "run",
        "turn",
        "id",
        "expired",
        "missing",
        "schema",
        "allowlist",
    ] {
        let mut policy = ToolPolicy::default()
            .require_approval("count")
            .approvals(move |r| {
                let mut grant = approved(r);
                if r.call.id == "b" {
                    match fault {
                        "arguments" => grant.request.call.arguments = json!({"n":1}),
                        "caller" => grant.request.caller = "other".into(),
                        "agent" => grant.request.agent = "other".into(),
                        "run" => grant.request.run_id = "other".into(),
                        "turn" => grant.request.turn_id = "other".into(),
                        "id" => grant.request.call.id = "a".into(),
                        "expired" => grant.expires_at_ms = 0,
                        "missing" => return None,
                        _ => {}
                    }
                }
                Some(grant)
            });
        if fault == "allowlist" {
            policy = policy.only(["other"]);
        }
        let counter = Counter::default();
        let report = execute_report(
            &agent(policy),
            &Batch(if fault == "schema" { 0 } else { 2 }),
            &[&counter],
            "start",
            None,
        );
        assert!(report.result.is_err(), "{fault}");
        assert!(report.tools.is_empty(), "{fault}");
        assert_eq!(counter.0.load(SeqCst), 0, "{fault}");
    }
}

#[test]
fn duplicate_ids_are_rejected_within_and_across_batches_and_revocation_stops_dispatch() -> Result<()>
{
    let active = Arc::new(AtomicBool::new(true));
    let flag = active.clone();
    let agent = agent(
        ToolPolicy::default()
            .require_approval("count")
            .approvals(move |r| flag.load(SeqCst).then(|| approved(r))),
    );
    let context = Invocation::default();
    let counter = Counter::default();
    let mut registry = ToolRegistry::new(&agent, &[&counter], &context)?;
    assert!(
        registry
            .authorize_batch(vec![call("a"), call("a")])
            .is_err()
    );
    assert!(registry.authorize_batch(vec![call(" ")]).is_err());
    let checked = registry.authorize_batch(vec![call("a")])?.remove(0);
    active.store(false, SeqCst);
    assert!(ToolRegistry::invoke(checked).is_err());
    assert_eq!(counter.0.load(SeqCst), 0);
    active.store(true, SeqCst);
    let checked = registry.authorize_batch(vec![call("b")])?.remove(0);
    let receipt = ToolRegistry::invoke(checked)?;
    assert_eq!(receipt.request.call.id, "b");
    assert_eq!(receipt.result?, json!(1));
    assert!(registry.authorize_batch(vec![call("b")]).is_err());
    assert_eq!(counter.0.load(SeqCst), 1);
    Ok(())
}

#[test]
fn invalid_output_cannot_enter_history_or_the_next_model_request() {
    let counter = Counter::default();
    let report = execute_report(
        &agent(ToolPolicy::default()),
        &Batch(9),
        &[&counter],
        "start",
        None,
    );
    assert_eq!(report.result.as_ref().unwrap_err().0, "invalid tool output");
    assert_eq!(report.tools[0].result, Some(json!(1)));
    assert!(report.tools[1].result.is_none());
    assert!(!format!("{report:?}").contains("invalid-private-result"));
    assert_eq!(counter.0.load(SeqCst), 2);
}

#[test]
fn conditional_approval_checks_the_validated_arguments() -> Result<()> {
    let policy =
        ToolPolicy::default().require_approval_when(|request| request.call.arguments["n"] == 2);
    let agent = agent(policy);
    let counter = Counter::default();
    let context = Invocation::default();
    let mut registry = ToolRegistry::new(&agent, &[&counter], &context)?;
    let mut protected = call("b");
    protected.arguments = json!({"n":2});
    assert!(
        registry
            .authorize_batch(vec![call("a"), protected])
            .is_err()
    );
    assert_eq!(counter.0.load(SeqCst), 0);
    assert!(registry.authorize_batch(vec![call("safe")]).is_ok());
    Ok(())
}
