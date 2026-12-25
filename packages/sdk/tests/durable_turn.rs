use agent360_sdk::{
    Agent, Contract, Effect, Input, Invocation, Message, ModelProvider, ModelRequest, Node, Role,
    SqliteStore, StateStore, Transition, TypedTask, durable::*, prelude::*, unix_time_ms,
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
static CALLS: AtomicUsize = AtomicUsize::new(0);
#[tool(args)]
fn qualify_lead(seats: u32) -> bool {
    CALLS.fetch_add(1, Ordering::SeqCst);
    seats >= 50
}
#[test]
fn continue_from_authorized_receipt() -> Result<()> {
    let path = std::env::temp_dir().join(agent360_core::telemetry::TraceContext::fresh().trace_id);
    let db = SqliteStore::open(&path)?;
    let open = |db| Queue::open(db, "local", "gtm", "operator", "r1", "p1", &|_, _| true);
    let q = open(&db)?;
    let first = Action {
        kind: Kind::Tool,
        id: "lead".into(),
        capability: "qualify_lead".into(),
        input_ref: "fixture".into(),
        approval: false,
    };
    q.admit(
        "turn",
        Admission {
            release: "r1".into(),
            policy: "p1".into(),
            agent: "gtm".into(),
            owner: "operator".into(),
            input_ref: "fixture".into(),
            deadline_ms: unix_time_ms() + 30000,
            calls: 2,
            grants: ["qualify_lead".into(), "chat".into()].into(),
            first,
        },
    )?;
    let old = q.claim("turn", "old", 150)?;
    let agent = Agent::new("gtm", "system", "fixture");
    let context = Invocation {
        application: "gtm".into(),
        caller: "operator".into(),
        run_id: "turn".into(),
        ..Default::default()
    };
    let (_, tool) = qualify_lead::register();
    let mut registry = ToolRegistry::new(&agent, &[tool.as_ref()], &context)?;
    q.recover(&old, |request| {
        let call = ToolCall {
            id: request.action.id.clone(),
            name: request.action.capability.clone(),
            arguments: json!({"seats":100}),
        };
        let checked = registry.authorize_batch(vec![call])?.pop().unwrap();
        let receipt = ToolRegistry::invoke(checked)?.result?;
        db.compare_exchange("protected-fixture", "result", None, receipt)?;
        Ok(Outcome {
            receipt_ref: "result".into(),
            next: Some(Action {
                id: "answer".into(),
                kind: Kind::Model,
                capability: "chat".into(),
                input_ref: "lead".into(),
                approval: false,
            }),
        })
    })?;
    std::thread::sleep(Duration::from_millis(160));
    let second = SqliteStore::open(&path)?;
    let next = open(&second)?;
    let replacement = next.claim("turn", "new", 1000)?;
    next.recover(&replacement, |request| {
        let previous = second
            .load("protected-fixture", &request.previous["lead"])?
            .unwrap();
        assert_eq!(previous.value, json!(true));
        let response = EchoProvider
            .complete(&ModelRequest {
                model: "fixture/echo".into(),
                messages: vec![Message::text(Role::User, previous.value.to_string())],
                tools: vec![],
                control: None,
                options: Default::default(),
                extensions: Default::default(),
            })
            .unwrap();
        assert!(!response.content.is_empty());
        Ok(Outcome {
            receipt_ref: "answer-ref".into(),
            next: None,
        })
    })?;
    assert_eq!(next.inspect("turn")?.phase, Phase::Completed);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    std::fs::remove_file(path).unwrap();
    Ok(())
}
#[test]
fn compile_plan() -> Result<()> {
    let plan = WorkflowBuilder::new("example")
        .contract::<Value, Value>()
        .step(Node {
            id: "copy".into(),
            version: "1".into(),
            task: Arc::new(TypedTask::new(|v: Value| Ok(v))),
            input: Input::Root,
            output: Contract::typed::<Value>(),
            next: Transition::End,
            effect: Effect::Pure,
            reviewer: None,
        })
        .compile()?;
    assert!(serde_json::to_value(plan).unwrap().is_array());
    Ok(())
}
