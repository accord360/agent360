//! Independent executor authored entirely against core. This test package's
//! dependencies do not include the default executor or SDK.
use agent360_core::{
    Error, Executor, Message, ModelProvider, ModelRequest, ModelResponse, Result, Role, RunStatus,
    RunStore, Tool, ToolDefinition, TypedTool,
};
use agent360_providers::EchoProvider;
use agent360_runtime::Runtime;
use agent360_storage::MemoryRunStore;
use serde::Deserialize;
use std::sync::Mutex;
struct Cell<T>(Mutex<T>);
impl<T: Copy> Cell<T> {
    fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }
    fn get(&self) -> T {
        *self.0.lock().unwrap()
    }
    fn set(&self, value: T) {
        *self.0.lock().unwrap() = value;
    }
}

/// Custom policy: ask for one tool action, invoke it, and return uppercase text.
/// It intentionally does not continue into the default model/tool loop.
struct OneToolExecutor<'a> {
    provider: &'a dyn ModelProvider,
    tool: &'a dyn Tool,
    calls: Cell<usize>,
}
impl Executor for OneToolExecutor<'_> {
    fn execute(&self, input: &str) -> Result<String> {
        self.calls.set(self.calls.get() + 1);
        let definition = self.tool.definition();
        let request = ModelRequest {
            control: None,
            model: "fixture/echo".into(),
            messages: vec![Message::text(Role::User, input)],
            tools: vec![definition.clone()],
            options: Default::default(),
            extensions: Default::default(),
        };
        match self.provider.complete(&request)?.content.into_iter().next() {
            Some(agent360_core::ContentBlock::ToolCall {
                name, arguments, ..
            }) if name == definition.name => {
                let output = self.tool.invoke(arguments)?;
                output
                    .as_str()
                    .map(str::to_uppercase)
                    .ok_or_else(|| Error("custom executor requires a string tool result".into()))
            }
            _ => Err(Error(
                "custom executor requires its configured tool call".into(),
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoInput {
    text: String,
}

fn echo_tool() -> impl Tool {
    TypedTool::new(
        ToolDefinition {
            name: "echo".into(),
            description: "Return text".into(),
            input_schema: serde_json::json!({
                "type": "object", "properties": {"text": {"type": "string"}},
                "required": ["text"], "additionalProperties": false
            }),
        },
        |input: EchoInput| Ok(input.text),
    )
}

#[test]
fn custom_executor_runs_directly_and_through_runtime_without_default_loop() {
    let tool = echo_tool();
    let custom = OneToolExecutor {
        provider: &EchoProvider,
        tool: &tool,
        calls: Cell::new(0),
    };
    let direct = custom.execute("hello core").unwrap();
    assert_eq!(direct, "HELLO CORE");
    let runtime = Runtime::new(MemoryRunStore::default());
    let run = runtime.run("custom-1", &custom, "hello core").unwrap();
    assert_eq!(run.output.as_deref(), Some(direct.as_str()));
    assert_eq!(run.input, "hello core");
    assert!(run.error.is_none());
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
    assert_eq!(runtime.store().get("custom-1").unwrap().output, run.output);
    assert_eq!(custom.calls.get(), 2);
    assert!(runtime.run("custom-1", &custom, "repeat").is_err());
    assert_eq!(
        custom.calls.get(),
        2,
        "duplicate ID must not execute an effect again"
    );
}

struct InvalidInputProvider;
impl ModelProvider for InvalidInputProvider {
    fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        Ok(ModelResponse::tool_call(
            "fixture",
            "call-1",
            "echo",
            serde_json::json!({"text":42}),
        ))
    }
}

#[test]
fn custom_executor_failure_is_recorded_through_the_same_runtime_seam() {
    let tool = echo_tool();
    let custom = OneToolExecutor {
        provider: &InvalidInputProvider,
        tool: &tool,
        calls: Cell::new(0),
    };
    assert!(
        custom
            .execute("hello")
            .unwrap_err()
            .to_string()
            .contains("invalid tool input")
    );
    let runtime = Runtime::new(MemoryRunStore::default());
    let run = runtime.run("bad-custom", &custom, "hello").unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.output.is_none());
    assert!(run.error.as_deref().unwrap().contains("invalid tool input"));
    assert_eq!(
        run.events.last().map(|e| (e.sequence, e.status)),
        Some((3, RunStatus::Failed))
    );
    assert_eq!(runtime.store().get("bad-custom").unwrap().error, run.error);
}
