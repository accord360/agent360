use agent360_core::{
    Error, Executor, ModelProvider, ModelRequest, ModelResponse, Result, RunRecord, RunStatus,
    RunStore, ToolDefinition,
};
use agent360_providers::EchoProvider;
use agent360_sdk::{Agent, Agent360Harness, ComponentKind, TypedTool};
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

#[derive(Deserialize)]
struct EchoInput {
    text: String,
}

struct CountingProvider {
    calls: Cell<usize>,
}
impl ModelProvider for CountingProvider {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        self.calls.set(self.calls.get() + 1);
        EchoProvider.complete(request)
    }
}

struct Uppercase<'a> {
    calls: &'a Cell<usize>,
}
impl Executor for Uppercase<'_> {
    fn execute(&self, input: &str) -> Result<String> {
        self.calls.set(self.calls.get() + 1);
        Ok(input.to_uppercase())
    }
}

#[test]
fn named_agents_and_custom_executor_share_resources_and_recorded_state() {
    let provider = CountingProvider {
        calls: Cell::new(0),
    };
    let tool_calls = Cell::new(0);
    let custom_calls = Cell::new(0);
    let tool = TypedTool::new(
        ToolDefinition {
            name: "echo".into(),
            description: "Echo".into(),
            input_schema: serde_json::json!({}),
        },
        |input: EchoInput| {
            tool_calls.set(tool_calls.get() + 1);
            Ok(input.text)
        },
    );
    let mut app = Agent360Harness::new(MemoryRunStore::default());
    app.register_agent(
        "z-agent",
        Agent::new("first", "Echo", "fixture/echo"),
        &provider,
        vec![&tool],
    )
    .unwrap();
    app.register_agent(
        "a-agent",
        Agent::new("second", "Echo", "fixture/echo"),
        &provider,
        vec![&tool],
    )
    .unwrap();
    app.register_executor(
        "custom",
        Uppercase {
            calls: &custom_calls,
        },
    )
    .unwrap();
    assert_eq!(
        app.components()
            .iter()
            .map(|c| (c.key, c.kind))
            .collect::<Vec<_>>(),
        vec![
            ("a-agent", ComponentKind::Agent),
            ("custom", ComponentKind::Executor),
            ("z-agent", ComponentKind::Agent)
        ]
    );
    assert_eq!(
        app.get("custom").unwrap().execute("hello").unwrap(),
        "HELLO"
    );
    assert_eq!(
        app.invoke("a-agent", "hello").unwrap(),
        "Echo tool returned: \"hello\""
    );
    let first = app.run("z-agent", "one", "hello").unwrap();
    let second = app.run("a-agent", "two", "again").unwrap();
    let third = app.run("custom", "three", "hello").unwrap();
    assert_eq!(first.output, Some("Echo tool returned: \"hello\"".into()));
    assert_eq!(third.output.as_deref(), Some("HELLO"));
    for run in [first, second, third] {
        assert_eq!(app.get_run(&run.id).unwrap().output, run.output);
        assert_eq!(
            run.events
                .iter()
                .map(|event| (event.sequence, event.status))
                .collect::<Vec<_>>(),
            vec![
                (1, RunStatus::Queued),
                (2, RunStatus::Running),
                (3, RunStatus::Succeeded)
            ]
        );
    }
    assert_eq!(
        provider.calls.get(),
        6,
        "three default invocations reuse one provider"
    );
    assert_eq!(
        tool_calls.get(),
        3,
        "the same tool instance serves both named agents"
    );
    assert_eq!(custom_calls.get(), 2);
    assert!(app.run("custom", "one", "duplicate").is_err());
    assert_eq!(
        custom_calls.get(),
        2,
        "run IDs are global and rejected before execution"
    );
}

struct CountedStore<'a> {
    inner: MemoryRunStore,
    creates: &'a Cell<usize>,
}
impl RunStore for CountedStore<'_> {
    fn create(&self, run: RunRecord) -> Result<()> {
        self.creates.set(self.creates.get() + 1);
        self.inner.create(run)
    }
    fn get(&self, id: &str) -> Result<RunRecord> {
        self.inner.get(id)
    }
    fn save(&self, sequence: u64, run: RunRecord) -> Result<()> {
        self.inner.save(sequence, run)
    }
}

#[test]
fn registration_errors_preserve_entries_and_missing_dispatch_creates_no_run() {
    let creates = Cell::new(0);
    let calls = Cell::new(0);
    let mut app = Agent360Harness::new(CountedStore {
        inner: MemoryRunStore::default(),
        creates: &creates,
    });
    app.register_executor("exact-key", Uppercase { calls: &calls })
        .unwrap();
    for key in ["", "  ", "exact-key"] {
        assert!(
            app.register_executor(key, Uppercase { calls: &calls })
                .is_err()
        );
    }
    assert!(
        app.register_agent(
            "exact-key",
            Agent::new("duplicate", "", ""),
            &EchoProvider,
            vec![]
        )
        .is_err()
    );
    assert_eq!(app.components().len(), 1);
    assert_eq!(app.invoke("exact-key", "hello").unwrap(), "HELLO");
    assert_eq!(creates.get(), 0, "direct invocation must not write a run");
    assert!(app.get("EXACT-KEY").is_err());
    assert!(app.invoke("missing", "hello").is_err());
    assert!(app.run("missing", "unknown", "hello").is_err());
    assert!(app.get_run("unknown").is_err());
    assert_eq!(
        creates.get(),
        0,
        "missing keys must fail before runtime creation"
    );
    assert_eq!(calls.get(), 1);
    app.run("exact-key", "known", "hello").unwrap();
    assert_eq!(creates.get(), 1);
}

struct Failing;
impl Executor for Failing {
    fn execute(&self, _: &str) -> Result<String> {
        Err(Error("custom execution failed".into()))
    }
}
#[test]
fn application_records_executor_errors_but_direct_invocation_returns_error() {
    let mut app = Agent360Harness::new(MemoryRunStore::default());
    app.register_executor("failed", Failing).unwrap();
    assert!(app.invoke("failed", "input").is_err());
    let run = app.run("failed", "failed-run", "input").unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(run.error.as_deref(), Some("custom execution failed"));
    assert!(run.output.is_none());
    assert_eq!(app.get_run("failed-run").unwrap().error, run.error);
}

#[test]
fn server_facade_lists_and_invokes_the_same_application_and_run_store() {
    let calls = Cell::new(0);
    let tool = TypedTool::new(
        ToolDefinition {
            name: "echo".into(),
            description: "Echo".into(),
            input_schema: serde_json::json!({}),
        },
        |input: EchoInput| Ok(input.text),
    );
    let mut app = Agent360Harness::new(MemoryRunStore::default());
    app.register_agent(
        "assistant",
        Agent::new("demo", "Echo", "fixture/echo"),
        &EchoProvider,
        vec![&tool],
    )
    .unwrap();
    app.register_executor("custom", Uppercase { calls: &calls })
        .unwrap();
    let api = agent360_server::RunApi::new(&app);
    assert_eq!(api.version(), agent360_core::API_VERSION);
    assert_eq!(api.components(), app.components());
    let agent_run = api.run("assistant", "api-run", "hello").unwrap();
    assert_eq!(
        agent_run.output.as_deref(),
        Some("Echo tool returned: \"hello\"")
    );
    assert_eq!(app.get_run("api-run").unwrap().output, agent_run.output);
    let custom_run = app.run("custom", "library-run", "hello").unwrap();
    assert_eq!(
        api.get_run("library-run").unwrap().output,
        custom_run.output
    );
    assert!(api.run("custom", "api-run", "duplicate").is_err());
    assert_eq!(
        calls.get(),
        1,
        "facade and library share the run ID namespace"
    );
    assert!(api.run("missing", "no-run", "hello").is_err());
    assert!(api.get_run("no-run").is_err());
}

#[test]
fn cli_demo_preserves_its_public_output_through_the_application_root() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_agent360"))
        .args(["demo", "hello"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        snapshot,
        serde_json::json!({
            "schema_version": 1, "id": "demo-1", "status": "succeeded",
            "input": "hello", "output": "Echo tool returned: \"hello\"", "error": null,
            "events": [
                {"sequence": 1, "status": "queued"},
                {"sequence": 2, "status": "running"},
                {"sequence": 3, "status": "succeeded"}
            ]
        })
    );
}
