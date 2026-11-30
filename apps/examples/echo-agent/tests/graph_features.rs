use agent360_core::{
    ComponentCall, Contract, GraphTask, Invocation, McpServer, ModelProvider, ModelRequest,
    ModelResponse, Result, RunStatus, Tool, ToolDefinition, TypedTask,
};
use agent360_sdk::{
    Application, ApplicationConfig, Effect, Graph, Input, Node, Transition, VerifiedCaller,
    tasks::{CallTask, PythonFunction},
};
use agent360_storage::MemoryRunStore;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
fn graph(id: &str, target: impl GraphTask + 'static) -> Graph {
    let n = Node {
        id: "step".into(),
        version: "1".into(),
        task: Arc::new(target),
        input: Input::Root,
        output: Contract::typed::<Value>(),
        next: Transition::End,
        effect: Effect::Pure,
        reviewer: None,
    };
    Graph {
        id: id.into(),
        version: "1".into(),
        start: "step".into(),
        nodes: BTreeMap::from([("step".into(), n)]),
        input: Contract::typed::<Value>(),
        output: Contract::typed::<Value>(),
        max_steps: 8,
    }
}
#[derive(Default)]
struct Mcp(Mutex<Vec<String>>);
impl McpServer for Mcp {
    fn tools(&self) -> Result<Vec<ToolDefinition>> {
        Ok(vec![ToolDefinition {
            name: "lookup".into(),
            description: "fixture".into(),
            input_schema: json!({}),
        }])
    }
    fn invoke(&self, tool: &str, args: Value, key: &str) -> Result<Value> {
        assert_eq!(tool, "lookup");
        self.0.lock().unwrap().push(key.into());
        Ok(args)
    }
}
struct EchoTool;
impl Tool for EchoTool {
    fn validate_input(&self, _: &serde_json::Value) -> Result<()> {
        Ok(())
    }
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "echo".into(),
            description: "echo".into(),
            input_schema: json!({}),
        }
    }
    fn invoke(&self, value: Value) -> Result<Value> {
        Ok(value)
    }
}
struct Model;
impl ModelProvider for Model {
    fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        Ok(ModelResponse::text("fixture", "model fixture"))
    }
}
#[test]
fn typed_config_tools_models_mcp_nested_graphs_and_startup_validation() {
    let server = Arc::new(Mcp::default());
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.tools.push(("echo".into(), Arc::new(EchoTool)));
    config.providers.push(("model".into(), Arc::new(Model)));
    config.mcp_servers.push(("catalog".into(), server.clone()));
    config.workflows = vec![
        (
            "inner".into(),
            graph("inner", TypedTask::new(|v: u64| Ok(v + 1))),
        ),
        (
            "outer".into(),
            graph(
                "outer",
                CallTask(ComponentCall::Workflow {
                    key: "inner".into(),
                }),
            ),
        ),
        (
            "tool".into(),
            graph("tool", CallTask(ComponentCall::Tool { key: "echo".into() })),
        ),
        (
            "model".into(),
            graph(
                "model",
                CallTask(ComponentCall::Model {
                    provider: "model".into(),
                    model: "fixture".into(),
                }),
            ),
        ),
        (
            "mcp".into(),
            graph(
                "mcp",
                CallTask(ComponentCall::Mcp {
                    server: "catalog".into(),
                    tool: "lookup".into(),
                }),
            ),
        ),
    ];
    let app = Application::from_config(config).unwrap();
    assert_eq!(app.mcp_servers(), vec!["catalog"]);
    assert_eq!(
        app.run_workflow("outer", "nested", json!(4), Invocation::default())
            .unwrap()
            .output,
        Some(json!(5))
    );
    assert_eq!(
        app.run_workflow("tool", "tool", json!({"a":1}), Invocation::default())
            .unwrap()
            .output,
        Some(json!({"a":1}))
    );
    assert_eq!(
        app.run_workflow("model", "model", Value::Null, Invocation::default())
            .unwrap()
            .output,
        Some(serde_json::to_value(ModelResponse::text("fixture", "model fixture")).unwrap())
    );
    app.run_workflow("mcp", "mcp", json!(4), Invocation::default())
        .unwrap();
    assert_eq!(server.0.lock().unwrap().len(), 1);
    let mut invalid = ApplicationConfig::new(MemoryRunStore::default());
    invalid.workflows.push((
        "bad".into(),
        graph(
            "bad",
            CallTask(ComponentCall::Tool {
                key: "missing".into(),
            }),
        ),
    ));
    assert!(Application::from_config(invalid).is_err());
}
fn python(function: &str) -> PythonFunction {
    let interpreter =
        std::env::var("AGENT360_TEST_PYTHON").unwrap_or_else(|_| "/usr/bin/python3".into());
    let version = std::process::Command::new(&interpreter)
        .args(["-c", "import platform; print(platform.python_version())"])
        .output()
        .unwrap();
    assert!(version.status.success());
    PythonFunction {
        interpreter: interpreter.into(),
        package_root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/python"),
        module: "functions".into(),
        function: function.into(),
        python_version: String::from_utf8(version.stdout).unwrap().trim().into(),
        requirements_lock: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/python/requirements.lock"),
        timeout: Duration::from_secs(10),
        environment: BTreeMap::new(),
        input: Contract::typed::<u64>(),
        output: Contract::typed::<u64>(),
    }
}
#[test]
fn packaged_python_json_contracts_runtime_pin_and_timeout() {
    let mut app = Application::new(MemoryRunStore::default());
    app.register_workflow("python", graph("python", python("double")))
        .unwrap();
    assert_eq!(
        app.run_workflow("python", "py", json!(4), Invocation::default())
            .unwrap()
            .output,
        Some(json!(8))
    );
    app.register_workflow("wrong", graph("wrong", python("wrong")))
        .unwrap();
    let failed = app
        .run_workflow("wrong", "wrong", json!(4), Invocation::default())
        .unwrap();
    assert_eq!(failed.status, RunStatus::Failed);
    assert!(failed.error.unwrap().contains("contract"));
    let mut slow = python("slow");
    slow.timeout = Duration::from_millis(20);
    app.register_workflow("slow", graph("slow", slow)).unwrap();
    assert!(
        app.run_workflow("slow", "slow", json!(4), Invocation::default())
            .unwrap()
            .error
            .unwrap()
            .contains("timed out")
    );
    let mut wrong_version = python("double");
    wrong_version.python_version = "0.0.0".into();
    app.register_workflow("version", graph("version", wrong_version))
        .unwrap();
    assert_eq!(
        app.run_workflow("version", "version", json!(4), Invocation::default())
            .unwrap()
            .status,
        RunStatus::Failed
    );
}
#[test]
fn nested_approval_pauses_parent_and_resumes_same_child_once() {
    let mut inner = graph("inner", TypedTask::new(|v: u64| Ok(v + 1)));
    inner.nodes.get_mut("step").unwrap().reviewer = Some("reviewer".into());
    let mut app = Application::new(MemoryRunStore::default());
    app.register_workflow("inner", inner).unwrap();
    app.register_workflow(
        "outer",
        graph(
            "outer",
            CallTask(ComponentCall::Workflow {
                key: "inner".into(),
            }),
        ),
    )
    .unwrap();
    let paused = app
        .run_workflow("outer", "parent", json!(1), Invocation::default())
        .unwrap();
    assert_eq!(paused.status, RunStatus::WaitingForApproval);
    let child = paused.steps["main/0:step"].pending_child.as_ref().unwrap();
    let inner = app.graph_run(child).unwrap();
    app.decide(
        child,
        inner.steps.keys().next().unwrap(),
        &VerifiedCaller::new("reviewer").unwrap(),
        true,
    )
    .unwrap();
    let done = app
        .run_workflow("outer", "parent", json!(1), Invocation::default())
        .unwrap();
    assert_eq!(done.output, Some(json!(2)));
}

#[test]
fn operator_reconciles_exact_simulated_effect_after_restart_without_repeating_it() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let effects = Arc::new(AtomicUsize::new(0));
    let path = std::env::temp_dir().join(format!(
        "agent360-reconcile-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    let build = || {
        let mut config =
            ApplicationConfig::new(agent360_storage::SqliteStore::open(&path).unwrap());
        config.runtime.operators.insert("operator".into());
        let effects = effects.clone();
        let mut flow = graph(
            "external",
            TypedTask::new(move |_: Value| -> Result<Value> {
                effects.fetch_add(1, Ordering::SeqCst);
                Err(agent360_core::Error(
                    "simulated effect committed before result was saved".into(),
                ))
            }),
        );
        flow.nodes.get_mut("step").unwrap().effect = agent360_sdk::Effect::Reconcile;
        config.workflows.push(("external".into(), flow));
        Application::from_config(config).unwrap()
    };
    let action = {
        let app = build();
        let failed = app
            .run_workflow(
                "external",
                "effect-1",
                json!({"operation":"fixture"}),
                Invocation::default(),
            )
            .unwrap();
        assert_eq!(failed.status, RunStatus::Failed);
        failed.steps["main/0:step"].action.clone()
    };
    let app = build();
    let operator = VerifiedCaller::new("operator").unwrap();
    assert!(
        app.reconcile_effect(
            "effect-1",
            "main/0:step",
            action.clone(),
            json!("verified"),
            &VerifiedCaller::new("other").unwrap()
        )
        .is_err()
    );
    assert!(
        app.reconcile_effect(
            "effect-1",
            "main/0:step",
            Value::Null,
            json!("verified"),
            &operator
        )
        .is_err()
    );
    app.reconcile_effect(
        "effect-1",
        "main/0:step",
        action.clone(),
        json!("verified"),
        &operator,
    )
    .unwrap();
    assert!(
        app.reconcile_effect(
            "effect-1",
            "main/0:step",
            action,
            json!("verified"),
            &operator
        )
        .is_err()
    );
    let done = app.resume_workflow("effect-1").unwrap();
    assert_eq!(done.output, Some(json!("verified")));
    assert_eq!(done.reconciliations.len(), 1);
    assert_eq!(effects.load(Ordering::SeqCst), 1);
    assert_eq!(done.steps["main/0:step"].attempt_history.len(), 1);
    assert!(done.steps["main/0:step"].attempt_history[0].error.is_some());
    drop(app);
    std::fs::remove_file(path).unwrap();
}
