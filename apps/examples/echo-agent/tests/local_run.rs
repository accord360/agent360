use agent360_core::{
    ModelProvider, ModelRequest, ModelResponse, Result, RunStatus, RunStore, ToolDefinition,
};
use agent360_providers::EchoProvider;
use agent360_runtime::Runtime;
use agent360_sdk::{Agent, AgentLoop, Executor, TypedTool};
use agent360_storage::MemoryRunStore;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoInput {
    text: String,
}

#[test]
fn local_tool_run_is_inspectable_and_rejects_stale_updates() {
    let tool = TypedTool::new(
        ToolDefinition {
            name: "echo".into(),
            description: "Echo".into(),
            input_schema: serde_json::json!({}),
        },
        |input: EchoInput| Ok(input.text),
    );
    let runtime = Runtime::new(MemoryRunStore::default());
    let agent = Agent::new("test", "Echo", "fixture/echo");
    assert_eq!(
        AgentLoop::new(&agent, &EchoProvider, &[&tool])
            .execute("hello")
            .unwrap(),
        "Echo tool returned: \"hello\""
    );
    let run = runtime
        .run(
            "one",
            &AgentLoop::new(&agent, &EchoProvider, &[&tool]),
            "hello",
        )
        .unwrap();
    assert_eq!(run.status, RunStatus::Succeeded);
    assert_eq!(run.output.as_deref(), Some("Echo tool returned: \"hello\""));
    assert_eq!(
        run.events
            .iter()
            .map(|e| (e.sequence, e.status))
            .collect::<Vec<_>>(),
        vec![
            (1, RunStatus::Queued),
            (2, RunStatus::Running),
            (3, RunStatus::Succeeded)
        ]
    );
    assert_eq!(runtime.store().get("one").unwrap().output, run.output);
    assert!(runtime.store().save(1, run).is_err());
    assert!(
        runtime
            .run(
                "one",
                &AgentLoop::new(&agent, &EchoProvider, &[&tool]),
                "again"
            )
            .is_err()
    );
}

struct MalformedProvider;
impl ModelProvider for MalformedProvider {
    fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        Ok(ModelResponse::tool_call(
            "fixture",
            "call-1",
            "echo",
            serde_json::json!({"text": 42}),
        ))
    }
}

#[test]
fn malformed_tool_input_is_recorded_as_a_failed_run() {
    let tool = TypedTool::new(
        ToolDefinition {
            name: "echo".into(),
            description: "Echo".into(),
            input_schema: serde_json::json!({}),
        },
        |_: EchoInput| -> Result<String> { panic!("invalid input must not execute") },
    );
    let runtime = Runtime::new(MemoryRunStore::default());
    let run = runtime
        .run(
            "bad",
            &AgentLoop::new(
                &Agent::new("test", "Echo", "fixture"),
                &MalformedProvider,
                &[&tool],
            ),
            "hello",
        )
        .unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.unwrap().contains("invalid tool input"));
    assert_eq!(
        runtime.store().get("bad").unwrap().status,
        RunStatus::Failed
    );
}

#[test]
fn model_call_budget_stops_a_run() {
    let mut agent = Agent::new("test", "Echo", "fixture");
    agent.max_model_calls = 0;
    let runtime = Runtime::new(MemoryRunStore::default());
    let run = runtime
        .run(
            "limited",
            &AgentLoop::new(&agent, &EchoProvider, &[]),
            "hello",
        )
        .unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(run.error.as_deref(), Some("model call limit reached"));
}
