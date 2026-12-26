use agent360_sdk::{
    AppAdapter, AppOperation, ConnectedApp, Function, McpServerDefinition, Project, ProjectSource,
    Result, isolation::Skill,
};
use serde_json::json;
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "custom");
struct Knowledge;
impl AppAdapter for Knowledge {
    fn id(&self) -> &str {
        "knowledge-driver"
    }
    fn operations(&self) -> Vec<AppOperation> {
        vec![AppOperation::typed::<String, String>(
            "lookup",
            &["documents.read"],
        )]
    }
    fn execute(
        &self,
        _: &str,
        _: serde_json::Value,
        _: &str,
        _: &str,
    ) -> Result<serde_json::Value> {
        panic!("discovery invoked handler")
    }
}
fn app() -> Result<ConnectedApp> {
    ConnectedApp::builder("company-knowledge")
        .adapter_ref("knowledge-driver")
        .operation::<String, String>("lookup", ["documents.read"])
        .build()
}
fn server(id: &str) -> Result<McpServerDefinition> {
    McpServerDefinition::builder(id)
        .endpoint_ref("company-search-origin")
        .tool::<String, String>("find")
        .requires_app("find", "company-knowledge", ["documents.read"])
        .build()
}
#[test]
fn unbundled_definitions_are_scoped() -> Result<()> {
    let builder = || Project::builder("acme", SRC);
    let register = || {
        Ok::<_, agent360_sdk::Error>(
            builder()
                .mcp_server(server("owned")?, SRC)
                .mcp_server(server("external")?, SRC)
                .connected_app(app()?, SRC),
        )
    };
    let active = register()?
        .app_adapter(Knowledge)
        .function(
            Function::new("times_two", "Double", |n: u32| Ok(n * 2)),
            SRC,
        )
        .skill(
            "reader",
            Skill {
                version: "v1".into(),
                instructions: "read".into(),
                resources: Default::default(),
                capabilities: Default::default(),
            },
            SRC,
        )
        .build()?;
    assert_eq!(active.function("times_two")?.invoke(json!(5))?, 10);
    let index = active.source_index()?;
    for key in [
        "connected-app/company-knowledge",
        "mcp-server/owned",
        "mcp-tool/owned.find",
        "mcp-tool/external.find",
        "function/times_two",
        "skill/reader",
    ] {
        assert_eq!(index.components[key], [SRC_PATH])
    }
    assert!(register()?.build().is_err());
    assert!(
        register()?
            .app_adapter(Knowledge)
            .connected_app(app()?, SRC)
            .build()
            .is_err()
    );
    assert!(
        builder()
            .mcp_server(server("missing")?, SRC)
            .build()
            .is_err()
    );
    assert!(
        McpServerDefinition::builder("x")
            .endpoint_ref("a")
            .tool::<String, String>("find")
            .requires_app("other", "company-knowledge", ["documents.read"])
            .build()
            .is_err()
    );
    let invalid = ConnectedApp::builder("x")
        .adapter(Knowledge)
        .operation::<String, String>("lookup", ["write"])
        .build()?;
    assert!(builder().connected_app(invalid, SRC).build().is_err());
    assert!(
        Project::builder("other", SRC)
            .build()?
            .function("times_two")
            .is_err()
    );
    assert_eq!(active.function("times_two")?.invoke(json!(4))?, 8);
    Ok(())
}
const SRC_PATH: &str = "src/agent360_src/project.rs";

struct Public(std::sync::Arc<std::sync::atomic::AtomicUsize>, &'static str);
impl agent360_sdk::McpServer for Public {
    fn tools(&self) -> Result<Vec<agent360_sdk::ToolDefinition>> {
        Ok(vec![agent360_sdk::ToolDefinition {
            name: "find".into(),
            description: "Find".into(),
            input_schema: AppOperation::typed::<String, String>("find", &[]).input,
        }])
    }
    fn invoke(&self, _: &str, input: serde_json::Value, _: &str) -> Result<serde_json::Value> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(json!(format!("{}:{}", self.1, input.as_str().unwrap())))
    }
}
#[test]
fn named_server_resolves_only_its_selected_operation() -> Result<()> {
    use agent360_sdk::{Callable, Effect, Invocation, WorkflowBuilder};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    let count = Arc::new(AtomicUsize::new(0));
    let public = |name: &'static str| {
        McpServerDefinition::builder(name)
            .endpoint_ref("local")
            .tool::<String, String>("find")
            .public_transport(Public(count.clone(), name))
            .build()
    };
    let project = Project::builder("search", SRC)
        .mcp_server(public("first")?, SRC)
        .mcp_server(public("second")?, SRC)
        .workflow(
            WorkflowBuilder::new("search-flow")
                .then(
                    Callable::<String, String>::mcp("second", "find").as_step("find", Effect::Pure),
                )
                .build()?,
            SRC,
        )
        .build()?;
    let host = project.host()?;
    let app = host.application();
    assert!(project.mcp_server("first")?.operation("hidden").is_err());
    assert!(project.mcp_server("unknown").is_err());
    let call = project.mcp_server("second")?.operation("find")?;
    assert_eq!(
        json!(call),
        json!(app.mcp_server("second")?.operation("find")?)
    );
    assert_eq!(count.load(SeqCst), 0);
    assert_eq!(
        app.execute_workflow("search-flow", json!("x"), Invocation::default())?
            .output,
        Some(json!("second:x"))
    );
    assert_eq!(count.load(SeqCst), 1);
    Ok(())
}

#[test]
fn optional_definitions_are_independent() -> Result<()> {
    use agent360_sdk::builtins::*;
    struct Calendar;
    impl AppAdapter for Calendar {
        fn id(&self) -> &str {
            "fixture"
        }
        fn operations(&self) -> Vec<AppOperation> {
            vec![AppOperation::typed::<String, Vec<String>>(
                "list",
                &["calendar.read"],
            )]
        }
        fn execute(
            &self,
            _: &str,
            _: serde_json::Value,
            _: &str,
            _: &str,
        ) -> Result<serde_json::Value> {
            panic!("no automatic activation")
        }
    }
    let project = || Project::builder("fixture", SRC);
    assert!(CATALOG.len() >= 12);
    let bare = project().build()?;
    assert!(
        bare.host()?
            .application()
            .composition_inventory()?
            .definitions
            .is_empty()
    );
    let server = || scheduling("fixture-server");
    assert!(project().mcp_server(server()?, SRC).build().is_err());
    let select = || {
        Ok::<_, agent360_sdk::Error>(
            project()
                .app_adapter(Calendar)
                .connected_app(calendar("fixture")?, SRC),
        )
    };
    assert!(select()?.build()?.mcp_server("scheduling").is_err());
    assert!(
        select()?
            .connected_app(calendar("fixture")?, SRC)
            .build()
            .is_err()
    );
    assert!(
        select()?
            .mcp_server(server()?, SRC)
            .mcp_server(server()?, SRC)
            .build()
            .is_err()
    );
    let custom = ConnectedApp::builder("calendar")
        .adapter(Calendar)
        .operation::<String, Vec<String>>("list", ["calendar.read"])
        .build()?;
    let custom = project()
        .connected_app(custom, SRC)
        .mcp_server(server()?, SRC)
        .build()?;
    let selected = select()?.mcp_server(server()?, SRC).build()?;
    for p in [custom, selected] {
        let live = p.host()?;
        let app = live.application();
        app.mcp_server("scheduling")?.operation("availability")?;
        assert!(app.mcp_server("scheduling")?.operation("unknown").is_err());
        assert_eq!(app.agents().count(), 0);
        assert_eq!(app.tools().count(), 0);
    }
    Ok(())
}

#[test]
fn host_resolves_workspace_and_memory_scope() -> Result<()> {
    use agent360_sdk::{
        builtins::{WorkspaceOperation, recall, workspace},
        isolation::{Artifact, Grant, Workspace},
        *,
    };
    use serde_json::Value;
    use std::sync::{Arc, Mutex};
    let ws = Arc::new(Mutex::new(Workspace::mount(
        "owner",
        true,
        [("test".into(), Artifact::File("document".into()))].into(),
    )?));
    let grant = |ctx: &Invocation| Grant::issue(&ctx.caller, u64::MAX, &["read"]);
    let make = |id: &str, op| workspace(id, op, ws.clone(), grant, |_, _| true);
    let mut p = Project::builder("workspace", SRC)
        .tool(make("read", WorkspaceOperation::Read), SRC)
        .tool(make("list", WorkspaceOperation::List), SRC)
        .tool(make("write", WorkspaceOperation::Write), SRC)
        .tool(
            recall("recall", |ctx| {
                if ctx.caller == "owner" {
                    Ok(vec!["mine".into()])
                } else {
                    Err(Error("access denied".into()))
                }
            }),
            SRC,
        );
    for key in ["write", "read", "list", "recall"] {
        let node = Node {
            id: "use".into(),
            task: Arc::new(tasks::CallTask(ComponentCall::Tool { key: key.into() })),
            input: Input::Root,
            output: Contract::typed::<Value>(),
            effect: Effect::Reconcile,
            next: Transition::End,
            reviewer: None,
            version: "1".into(),
        };
        p = p.workflow(
            Graph {
                id: key.into(),
                version: "1".into(),
                max_steps: 1,
                input: Contract::typed::<Value>(),
                output: Contract::typed::<Value>(),
                start: "use".into(),
                nodes: [("use".into(), node)].into(),
            },
            SRC,
        );
    }
    let host = p.build()?.host()?;
    let app = host.application();
    let run = |key: &str, id: &str, input: Value, owner: &str| {
        app.run_workflow(
            key,
            id,
            input,
            Invocation {
                caller: owner.into(),
                ..Default::default()
            },
        )
    };
    let first = run("list", "one", json!({}), "owner")?;
    assert_eq!(first.output, Some(json!(["test"])), "{:?}", first.error);
    assert_eq!(
        run("recall", "two", json!({}), "owner")?.output,
        Some(json!(["mine"]))
    );
    for (k, id, v, user) in [
        ("recall", "three", json!({}), "other"),
        ("read", "four", json!({"path":"test"}), "other"),
        ("read", "five", json!({"path":"../test"}), "owner"),
        (
            "write",
            "six",
            json!({"path":"test","text":"modified"}),
            "owner",
        ),
    ] {
        assert_eq!(run(k, id, v, user)?.status, RunStatus::Failed);
    }
    assert_eq!(
        run("read", "seven", json!({"path":"test"}), "owner")?.output,
        Some(json!("document"))
    );
    Ok(())
}
