use agent360_adapters::incoming::api::{
    http,
    slack::{SlackAdapter, SlackDelivery, SlackMessage},
};
use agent360_adapters::slack::SlackAdmission;
use agent360_application::{
    Agent, AgentPolicy, AgentRegistration, AgentStrategy, Application, ApplicationConfig,
    ChatSurface, Effect, Graph, IncomingEvent, Input, LongTermMemory, Node, RuntimeSettings,
    Transition, Trigger, TriggeredWorkflow, VerifiedCaller, tasks::CallTask,
};
use agent360_core::StepHost;
use agent360_core::{
    ComponentCall, Contract, Invocation, Message, ModelProvider, ModelRequest, ModelResponse,
    Result, RunStatus, StateStore, TypedTask, telemetry,
};
use agent360_storage::{MemoryRunStore, SqliteStore};
use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, Request},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

#[derive(Default)]
struct Provider {
    seen: Mutex<Vec<Vec<Message>>>,
}
impl ModelProvider for Provider {
    fn complete(&self, request: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        self.seen.lock().unwrap().push(request.messages.clone());
        Ok(ModelResponse::text(
            "fixture",
            format!("reply:{}", request.messages.last().unwrap().text_content()),
        ))
    }
}
fn flow(id: &str, target: &str) -> Graph {
    let node = Node {
        id: "answer".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::Agent { key: target.into() })),
        input: Input::Root,
        output: Contract::typed::<String>(),
        next: Transition::End,
        effect: Effect::Pure,
        reviewer: None,
    };
    Graph {
        id: id.into(),
        version: "1".into(),
        start: "answer".into(),
        nodes: BTreeMap::from([("answer".into(), node)]),
        input: Contract::typed::<String>(),
        output: Contract::typed::<String>(),
        max_steps: 8,
    }
}
fn config<S: agent360_core::RunStore + 'static>(
    store: Arc<S>,
    provider: Arc<Provider>,
) -> ApplicationConfig<'static, Arc<S>> {
    let mut c = ApplicationConfig::new(store.clone());
    c.runtime = RuntimeSettings {
        application: "platform-test".into(),
        release: "release-1".into(),
        ..RuntimeSettings::default()
    };
    c.conversation_store = Some(Arc::new(MemoryRunStore::default()));
    c.memory_store = Some(Arc::new(MemoryRunStore::default()));
    for agent in ["sales", "hr"] {
        c.agents.push(AgentRegistration::Owned {
            key: agent.into(),
            agent: Agent::new(agent, "Answer", "fixture"),
            provider: provider.clone(),
            tools: vec![],
        });
        c.agents
            .iter_mut()
            .find(|registration| registration.key() == agent)
            .unwrap()
            .agent_mut()
            .policy = AgentPolicy {
            surfaces: BTreeSet::from(["web".into(), "slack".into()]),
            short_term_messages: 4,
            long_term: Some(LongTermMemory {
                retention_seconds: 100,
                max_entries: 10,
                retrieve_limit: 4,
                write_after_reply: false,
            }),
            ..AgentPolicy::default()
        };
        c.workflows.push((
            format!("{agent}-flow"),
            flow(&format!("{agent}-flow"), agent),
        ));
        c.triggered_workflows.push(TriggeredWorkflow {
            trigger: "user-message".into(),
            target: Some(agent.into()),
            workflow: format!("{agent}-flow"),
            translate: Ok,
        });
    }
    c.surfaces = vec![
        ("web".into(), ChatSurface::Web),
        ("slack".into(), ChatSurface::Slack),
    ];
    c.triggers = vec![("user-message".into(), Trigger::UserMessage)];
    c
}
fn event(target: &str, surface: &str, id: &str, thread: &str) -> IncomingEvent {
    IncomingEvent {
        trigger: "user-message".into(),
        event_id: id.into(),
        target: Some(target.into()),
        surface: Some(surface.into()),
        thread: Some(thread.into()),
        conversation: None,
        payload: json!("private customer question"),
    }
}
#[derive(Default)]
struct Signals(Mutex<Vec<telemetry::Signal>>);
impl telemetry::TelemetrySink for Signals {
    fn record(&self, signal: telemetry::Signal) {
        self.0.lock().unwrap().push(signal)
    }
}
fn signals() -> Arc<Signals> {
    static SIGNALS: std::sync::OnceLock<Arc<Signals>> = std::sync::OnceLock::new();
    SIGNALS
        .get_or_init(|| {
            let signals = Arc::new(Signals::default());
            assert!(telemetry::install(signals.clone()).is_ok());
            signals
        })
        .clone()
}
#[derive(Default)]
struct Delivery(Mutex<BTreeSet<String>>, Mutex<Vec<SlackAdmission>>);
impl SlackDelivery for Delivery {
    fn observe_admission(&self, _: &SlackMessage, stage: SlackAdmission) {
        self.1.lock().unwrap().push(stage);
    }
    fn deliver(&self, _: &str, _: &str, _: &Value, key: &str) -> Result<()> {
        self.0.lock().unwrap().insert(key.into());
        Ok(())
    }
}
#[test]
fn studio_run_pages_filter_binding_before_paging_and_inspect_the_model_loop() {
    let app = Application::from_config(config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    ))
    .unwrap();
    let caller = VerifiedCaller::new("studio-viewer").unwrap();
    let mut sales = BTreeSet::new();
    for (agent, id) in [("sales", "a"), ("hr", "b"), ("sales", "c")] {
        let run = app
            .dispatch(event(agent, "web", id, id), &caller, None)
            .unwrap()
            .run;
        if agent == "sales" {
            sales.insert(run.id);
        }
    }
    let binding = json!(["user-message", "sales"]).to_string();
    for offset in 0..2 {
        let (rows, more) = app
            .studio_run_page(&caller, offset, 1, Some(&binding), |r| {
                r["status"] == "succeeded"
            })
            .unwrap();
        assert_eq!(more, offset == 0);
        assert_eq!(rows.len(), 1);
        let id = rows[0]["id"].as_str().unwrap();
        assert!(sales.remove(id));
        assert_eq!(rows[0]["agents"], json!(["sales"]));
        let (_, detail) = app.studio_trace(&caller, id).unwrap();
        let flow = &detail["flow"];
        assert_eq!(flow["graph"]["start"], "answer");
        let record = &flow["visits"][0]["attempts"][0]["loops"][0];
        assert_eq!(record["agent"], "sales");
        assert_eq!(record["iterations"][0]["attempts"], 1);
        assert_eq!(record["finish"], "completed");
        assert!(!flow.to_string().contains("private customer question"));
    }
    assert!(sales.is_empty());
    let outsider = VerifiedCaller::new("unrelated").unwrap();
    let (rows, more) = app
        .studio_run_page(&outsider, 0, 1, Some(&binding), |_| true)
        .unwrap();
    assert!(rows.is_empty() && !more);
    let missing = json!(["another-trigger", "sales"]).to_string();
    let (rows, _) = app
        .studio_run_page(&caller, 0, 1, Some(&missing), |_| true)
        .unwrap();
    assert!(rows.is_empty());
}

#[test]
fn shared_trigger_surfaces_dedup_scope_memory_and_trace_are_real_paths() {
    let signals = signals();
    let store = Arc::new(MemoryRunStore::default());
    let provider = Arc::new(Provider::default());
    let app = Application::from_config(config(store.clone(), provider.clone())).unwrap();
    let caller = VerifiedCaller::new("verified-raw-user-id").unwrap();
    let trace = telemetry::TraceContext::fresh();
    let sales = app
        .dispatch(
            event("sales", "web", "web-1", "web-thread"),
            &caller,
            Some(&trace.header()),
        )
        .unwrap();
    assert_eq!(sales.run.status, RunStatus::Succeeded);
    assert_eq!(
        sales
            .messages
            .iter()
            .filter(|m| m.author == "sales")
            .count(),
        1
    );
    let duplicate = app
        .dispatch(event("sales", "web", "web-1", "web-thread"), &caller, None)
        .unwrap();
    assert_eq!(sales.run.id, duplicate.run.id);
    assert_eq!(provider.seen.lock().unwrap().len(), 1);
    let hr = app
        .dispatch(event("hr", "web", "hr-1", "hr-thread"), &caller, None)
        .unwrap();
    assert_eq!(hr.messages.iter().filter(|m| m.author == "hr").count(), 1);
    app.bind_surface_user(&caller, "slack", "workspace", "U123")
        .unwrap();
    let delivery = Delivery::default();
    let adapter = SlackAdapter {
        surface: "slack".into(),
        trigger: "user-message".into(),
    };
    let slack_event = || SlackMessage {
        message_ts: None,
        event_id: "slack-1".into(),
        team: "workspace".into(),
        external_user: "U123".into(),
        channel: "channel".into(),
        thread: "thread".into(),
        agent: "sales".into(),
        content: json!("private customer question"),
    };
    let slack = adapter
        .handle(&app, slack_event(), &caller, None, &delivery)
        .unwrap();
    adapter
        .handle(&app, slack_event(), &caller, None, &delivery)
        .unwrap();
    assert_ne!(sales.conversation, slack.conversation);
    assert_eq!(delivery.0.lock().unwrap().len(), 1);
    let other = VerifiedCaller::new("other-verified-user").unwrap();
    assert!(
        app.conversation(&other, sales.conversation.as_ref().unwrap())
            .is_err()
    );
    app.remember(&caller, "sales", "fact", "sales-only", 10)
        .unwrap();
    assert_eq!(app.recall(&caller, "sales", 11).unwrap().len(), 1);
    assert!(app.recall(&caller, "hr", 11).unwrap().is_empty());
    assert!(app.recall(&other, "sales", 11).unwrap().is_empty());
    assert!(app.recall(&caller, "sales", 111).unwrap().is_empty());
    let saved = store
        .load(
            telemetry::TRACE_SCOPE,
            &telemetry::propagation_key("platform-test", &sales.run.id),
        )
        .unwrap()
        .unwrap();
    let saved: telemetry::TraceContext = serde_json::from_value(saved.value).unwrap();
    assert_ne!(saved.trace_id, trace.trace_id);
    // Storage now emits telemetry too; inspect a snapshot without holding the sink lock.
    let all = signals.0.lock().unwrap().clone();
    let flow: Vec<_> = all
        .iter()
        .filter(|s| s.context.trace_id == saved.trace_id)
        .collect();
    for operation in [
        telemetry::DISPATCH,
        telemetry::WORKFLOW,
        telemetry::STEP,
        telemetry::AGENT,
        telemetry::MODEL,
        telemetry::CHECKPOINT,
    ] {
        assert!(
            flow.iter().any(|s| s.operation == operation),
            "missing {operation}"
        );
    }
    assert!(flow.iter().any(|s| s.parent_span_id.is_some()));
    assert!(!format!("{flow:?}").contains("private customer"));
    assert!(flow.iter().any(|s| s.link.as_ref() == Some(&trace)));
    assert_eq!(
        flow.iter()
            .filter(|s| s.operation == telemetry::DISPATCH && s.parent_span_id.is_none())
            .count(),
        1
    );
    assert!(!format!("{flow:?}").contains(caller.id()));
    let hr_trace = store
        .load(
            telemetry::TRACE_SCOPE,
            &telemetry::propagation_key("platform-test", &hr.run.id),
        )
        .unwrap()
        .unwrap();
    assert_ne!(hr_trace.value["trace_id"], json!(trace.trace_id));
    let web_next = app
        .dispatch(
            event("sales", "web", "web-2", "web-thread"),
            &caller,
            Some(&trace.header()),
        )
        .unwrap();
    let slack_next = adapter
        .handle(
            &app,
            SlackMessage {
                event_id: "slack-2".into(),
                ..slack_event()
            },
            &caller,
            None,
            &delivery,
        )
        .unwrap();
    let mut ids = std::collections::BTreeSet::new();
    for result in [&sales, &web_next, &slack, &slack_next] {
        let state = store
            .load(
                telemetry::TRACE_SCOPE,
                &telemetry::propagation_key("platform-test", &result.run.id),
            )
            .unwrap()
            .unwrap();
        assert!(ids.insert(state.value["trace_id"].as_str().unwrap().to_owned()));
    }
    assert!(!ids.contains(&trace.trace_id));
}
struct Identity;
impl http::IdentityVerifier for Identity {
    fn studio_access(&self, headers: &HeaderMap) -> Option<http::StudioAccess> {
        let caller = self.verify(headers).ok()?;
        Some(http::StudioAccess {
            caller,
            traces: !headers.contains_key("x-fixture-deny"),
            execute: false,
            edit: false,
            preview: false,
            publish: false,
            components: if headers.contains_key("x-sales-only") {
                Some(BTreeSet::from(["agent/sales".into()]))
            } else {
                headers.contains_key("x-limited").then(Default::default)
            },
        })
    }
    fn verify(&self, headers: &HeaderMap) -> Result<VerifiedCaller> {
        match headers.get("authorization").and_then(|v| v.to_str().ok()) {
            Some("Bearer fixture") => VerifiedCaller::new("http-caller"),
            Some("Bearer other") => VerifiedCaller::new("other"),
            Some("Bearer retry") => VerifiedCaller::new("retry-owner"),
            _ => Err(agent360_core::Error("unauthorized".into())),
        }
    }
    fn trace_context(&self, headers: &HeaderMap) -> Option<telemetry::TraceContext> {
        headers
            .get(telemetry::TRACEPARENT)
            .and_then(|h| h.to_str().ok())
            .and_then(telemetry::TraceContext::parse)
    }
}
#[tokio::test]
async fn actual_http_chat_stream_and_scoped_event_replay() {
    let app = Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            Arc::new(Provider::default()),
        ))
        .unwrap(),
    );
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let body = json!({"event_id":"http-1","thread":"session","content":"hello"}).to_string();
    let request = |route: &str, token: &str| {
        Request::builder()
            .method("POST")
            .uri(route)
            .header("content-type", "application/json")
            .header("authorization", token)
            .body(Body::from(body.clone()))
            .unwrap()
    };
    assert_eq!(
        router
            .clone()
            .oneshot(request("/v1/agents/sales/chat", "bad"))
            .await
            .unwrap()
            .status(),
        401
    );
    let response = router
        .clone()
        .oneshot(request("/v1/agents/sales/chat", "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let result: agent360_application::DispatchResult = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result.run.status, RunStatus::Succeeded);
    let response = router
        .clone()
        .oneshot(request("/v1/agents/sales/chat/stream", "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let text = String::from_utf8(
        to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(text.contains("event: execution"));
    assert!(text.contains("event: result"));
    let poll = |cursor: &str, subject: &str| {
        Request::builder()
            .uri(format!("/v1/runs/{}/observation", result.run.id))
            .header("authorization", subject)
            .header("x-agent360-cursor", cursor)
            .body(Body::empty())
            .unwrap()
    };
    let cursor =
        json!({"application":"platform-test","run":result.run.id,"sequence":0}).to_string();
    let response = router
        .clone()
        .oneshot(poll(&cursor, "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let page: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(page["kind"], "committed");
    assert!(!page["events"].as_array().unwrap().is_empty());
    assert_eq!(
        router
            .clone()
            .oneshot(poll(&cursor, "Bearer other"))
            .await
            .unwrap()
            .status(),
        404
    );
    let response = router
        .clone()
        .oneshot(poll(&page["cursor"].to_string(), "Bearer fixture"))
        .await
        .unwrap();
    let page: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(page["events"], json!([]));
    let request = Request::builder()
        .uri(format!("/v1/runs/{}/events", result.run.id))
        .header("authorization", "Bearer other")
        .body(Body::empty())
        .unwrap();
    assert_eq!(router.oneshot(request).await.unwrap().status(), 404);
}
#[test]
fn configured_cron_and_webhook_share_dispatch_and_dedup() {
    let capture = signals();
    let store = Arc::new(MemoryRunStore::default());
    let mut c = config(store.clone(), Arc::new(Provider::default()));
    let n = Node {
        id: "echo".into(),
        version: "1".into(),
        task: Arc::new(TypedTask::new(|v: Value| Ok(v))),
        input: Input::Root,
        output: Contract::typed::<Value>(),
        next: Transition::End,
        effect: Effect::Pure,
        reviewer: None,
    };
    c.workflows.push((
        "background".into(),
        Graph {
            id: "background".into(),
            version: "1".into(),
            start: "echo".into(),
            nodes: BTreeMap::from([("echo".into(), n)]),
            input: Contract::typed::<Value>(),
            output: Contract::typed::<Value>(),
            max_steps: 2,
        },
    ));
    c.triggers.push((
        "hourly".into(),
        Trigger::Cron {
            expression: "0 0 * * * * *".into(),
        },
    ));
    c.triggers.push(("hook".into(), Trigger::Webhook));
    c.triggers.push((
        "parallel-hourly".into(),
        Trigger::Cron {
            expression: "0 0 * * * * *".into(),
        },
    ));
    for key in ["hourly", "parallel-hourly", "hook"] {
        c.triggered_workflows.push(TriggeredWorkflow {
            trigger: key.into(),
            target: None,
            workflow: "background".into(),
            translate: Ok,
        });
    }
    let file = std::env::temp_dir().join(telemetry::TraceContext::fresh().trace_id);
    let mut durable = config(
        Arc::new(SqliteStore::open(&file).unwrap()),
        Arc::new(Provider::default()),
    );
    durable.triggers = c.triggers.clone();
    durable.workflows = c.workflows.clone();
    for key in ["hourly", "parallel-hourly", "hook"] {
        durable.triggered_workflows.push(TriggeredWorkflow {
            trigger: key.into(),
            target: None,
            workflow: "background".into(),
            translate: Ok,
        });
    }
    let scheduled = Application::from_config(durable).unwrap();
    let plan = agent360_application::triggers::Schedule {
        expression: "0 0 * * * * *".into(),
        timezone: "UTC".into(),
        offsets: [(-1, 0)].into(),
        missed: agent360_application::triggers::Missed::CatchUp,
    };
    let gate = std::sync::Barrier::new(2);
    let enqueue = || {
        gate.wait();
        scheduled.enqueue_due("hourly", &plan, 0)
    };
    let work = std::thread::scope(|scope| {
        let a = scope.spawn(enqueue);
        let b = scope.spawn(enqueue);
        [a.join().unwrap(), b.join().unwrap()]
            .into_iter()
            .flatten()
            .flatten()
            .collect::<Vec<_>>()
    });
    assert_eq!(work.len(), 1);
    assert!(
        scheduled
            .enqueue_due("hourly", &plan, 0)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        scheduled.graph_run(&work[0]).unwrap().status,
        RunStatus::Queued
    );
    drop(scheduled);
    std::fs::remove_file(file).unwrap();
    let app = Application::from_config(c).unwrap();
    let first = app.tick(0).unwrap();
    assert_eq!(first.len(), 2);
    assert!(app.tick(0).unwrap().is_empty());
    assert_eq!(app.tick(7200).unwrap().len(), 4);
    let caller = VerifiedCaller::new("verified-service").unwrap();
    let hook = |id: &str| {
        app.dispatch(
            IncomingEvent {
                trigger: "hook".into(),
                event_id: id.into(),
                target: None,
                surface: None,
                thread: None,
                conversation: None,
                payload: json!({"task":1}),
            },
            &caller,
            None,
        )
        .unwrap()
    };
    let result = hook("delivery");
    assert_eq!(result.run.id, hook("delivery").run.id);
    let other = hook("delivery-2");
    let mut traces = std::collections::BTreeSet::new();
    for root in [&first[0], &first[1], &result, &other] {
        let saved = store
            .load(
                telemetry::TRACE_SCOPE,
                &telemetry::propagation_key("platform-test", &root.run.id),
            )
            .unwrap()
            .unwrap();
        assert!(traces.insert(saved.value["trace_id"].as_str().unwrap().to_owned()));
        let records = capture.0.lock().unwrap();
        let events = records
            .iter()
            .filter(|s| s.context.trace_id == saved.value["trace_id"])
            .collect::<Vec<_>>();
        let root_span = events
            .iter()
            .find(|s| s.parent_span_id.is_none() && s.operation == telemetry::DISPATCH)
            .unwrap();
        assert!(matches!(root_span.trigger, Some("cron" | "webhook")));
        let workflow = events
            .iter()
            .find(|s| {
                s.operation == telemetry::WORKFLOW
                    && s.parent_span_id.as_ref() == Some(&root_span.context.span_id)
            })
            .unwrap();
        assert!(events.iter().any(|s| s.operation == telemetry::STEP
            && s.parent_span_id.as_ref() == Some(&workflow.context.span_id)
            && s.activity.as_ref().unwrap().target.as_deref() == Some("echo")));
    }
    assert_eq!(result.run.output, Some(json!({"task":1})));
}
#[test]
fn sqlite_optional_capability_reopens_and_rejects_stale_writer() {
    let path = std::env::temp_dir().join(format!(
        "agent360-state-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    {
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store
                .compare_exchange("memory", "key", None, json!(1))
                .unwrap(),
            1
        );
    }
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(
        store.load("memory", "key").unwrap().unwrap().value,
        json!(1)
    );
    assert!(
        store
            .compare_exchange("memory", "key", None, json!(2))
            .is_err()
    );
    assert_eq!(
        store
            .compare_exchange("memory", "key", Some(1), json!(2))
            .unwrap(),
        2
    );
    drop(store);
    let _ = std::fs::remove_file(path);
}

#[test]
fn runtime_users_and_verified_surface_links_persist_without_transferring_identity() {
    let path = std::env::temp_dir().join(format!(
        "agent360-users-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    let caller = VerifiedCaller::new("stable-app-principal").unwrap();
    let other = VerifiedCaller::new("another-principal").unwrap();
    let original = {
        let store = Arc::new(SqliteStore::open(&path).unwrap());
        let app = Application::from_config(config(store, Arc::new(Provider::default()))).unwrap();
        let user = app.ensure_user(&caller).unwrap();
        let link = app
            .bind_surface_user(&caller, "slack", "workspace-A", "U1")
            .unwrap();
        assert_eq!(link.user_id, user.user_id);
        assert!(
            app.bind_surface_user(&other, "slack", "workspace-A", "U1")
                .is_err()
        );
        app.bind_surface_user(&other, "slack", "workspace-B", "U1")
            .unwrap();
        app.bind_surface_user(&other, "web", "workspace-A", "U1")
            .unwrap();
        user.user_id
    };
    let store = Arc::new(SqliteStore::open(&path).unwrap());
    let app =
        Application::from_config(config(store.clone(), Arc::new(Provider::default()))).unwrap();
    assert_eq!(app.ensure_user(&caller).unwrap().user_id, original);
    assert_eq!(
        app.resolve_surface_user("slack", "workspace-A", "U1")
            .unwrap()
            .id(),
        caller.id()
    );
    assert_eq!(
        app.resolve_surface_user("slack", "workspace-B", "U1")
            .unwrap()
            .id(),
        other.id()
    );
    let mut different = config(store, Arc::new(Provider::default()));
    different.runtime.application = "other-app".into();
    let different = Application::from_config(different).unwrap();
    assert_ne!(different.ensure_user(&caller).unwrap().user_id, original);
    assert!(
        different
            .resolve_surface_user("slack", "workspace-A", "U1")
            .is_err()
    );
    drop(app);
    drop(different);
    let _ = std::fs::remove_file(path);
}
#[test]
fn trigger_to_approval_restart_keeps_trace_and_canonical_users() {
    let observed = signals();
    let path = std::env::temp_dir().join(format!(
        "agent360-trigger-resume-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    let caller = VerifiedCaller::new("requesting-person").unwrap();
    let reviewer = VerifiedCaller::new("reviewer").unwrap();
    let incoming = event("sales", "web", "approval-turn", "session");
    let trace = telemetry::TraceContext::fresh();
    let build = || {
        let store = Arc::new(SqliteStore::open(&path).unwrap());
        let mut c = config(store.clone(), Arc::new(Provider::default()));
        c.conversation_store = Some(store.clone());
        c.memory_store = Some(store);
        c.workflows
            .iter_mut()
            .find(|(k, _)| k == "sales-flow")
            .unwrap()
            .1
            .nodes
            .get_mut("answer")
            .unwrap()
            .reviewer = Some("reviewer".into());
        Application::from_config(c).unwrap()
    };
    let paused = {
        let app = build();
        let result = app
            .dispatch(incoming.clone(), &caller, Some(&trace.header()))
            .unwrap();
        assert_eq!(result.run.status, RunStatus::WaitingForApproval);
        assert_eq!(
            result.run.context.user_id,
            Some(app.ensure_user(&caller).unwrap().user_id)
        );
        result
    };
    let app = build();
    let step = paused.run.steps.keys().next().unwrap();
    app.decide(&paused.run.id, step, &reviewer, true).unwrap();
    drop(app);
    let app = build();
    let recovered = app.resume_pending().unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id, paused.run.id);
    assert_eq!(recovered[0].status, RunStatus::Succeeded);
    let completed = app.dispatch(incoming, &caller, None).unwrap();
    assert_eq!(completed.run.status, RunStatus::Succeeded);
    assert_eq!(
        completed.run.steps[step]
            .approval
            .as_ref()
            .unwrap()
            .decided_by,
        Some(app.ensure_user(&reviewer).unwrap().user_id)
    );
    assert!(app.decide(&paused.run.id, step, &reviewer, true).is_err());
    let all = observed.0.lock().unwrap();
    let child_trace = all
        .iter()
        .find(|s| s.link.as_ref() == Some(&trace))
        .unwrap()
        .context
        .trace_id
        .clone();
    let flow: Vec<_> = all
        .iter()
        .filter(|s| s.context.trace_id == child_trace)
        .collect();
    assert!(
        flow.iter()
            .filter(|s| s.operation == telemetry::DISPATCH)
            .count()
            >= 2
    );
    assert!(flow.iter().any(|s| s.operation == telemetry::APPROVAL));
    let ids: BTreeSet<_> = flow.iter().map(|s| &s.context.span_id).collect();
    assert_eq!(ids.len(), flow.len());
    assert!(
        completed
            .messages
            .iter()
            .any(|m| m.author_user == completed.run.context.user_id)
    );
    drop(all);
    drop(app);
    let _ = std::fs::remove_file(path);
}

#[derive(Default)]
struct ToolProvider {
    seen: Mutex<Vec<Vec<Message>>>,
}
impl ModelProvider for ToolProvider {
    fn complete(&self, request: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        self.seen.lock().unwrap().push(request.messages.clone());
        if matches!(
            request.messages.last().unwrap().role,
            agent360_core::Role::Tool
        ) {
            return Ok(ModelResponse::text("fixture", "Qualified Acme"));
        }
        Ok(ModelResponse::tool_call(
            "fixture",
            "call-1",
            "lookup",
            json!({"customer":"Acme","private_token":"do-not-retain"}),
        ))
    }
}
#[test]
fn later_turn_has_structured_redacted_tool_pairs_and_long_term_writes_are_explicit() {
    let provider = Arc::new(ToolProvider::default());
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lookup {
        customer: String,
        private_token: String,
    }
    let tool = Arc::new(agent360_core::TypedTool::new(
        agent360_core::ToolDefinition {
            name: "lookup".into(),
            description: "fixture lookup".into(),
            input_schema: json!({}),
        },
        |v: Lookup| {
            assert!(!v.private_token.is_empty());
            Ok(json!({"customer":v.customer,"tier":"business"}))
        },
    ));
    let store = Arc::new(MemoryRunStore::default());
    let mut c = config(store.clone(), Arc::new(Provider::default()));
    let replacement_policy = c
        .agents
        .iter()
        .find(|registration| registration.key() == "sales")
        .unwrap()
        .agent()
        .policy
        .clone();
    c.agents
        .retain(|entry| !matches!(entry,AgentRegistration::Owned{key,..} if key=="sales"));
    c.agents.push(AgentRegistration::Owned {
        key: "sales".into(),
        agent: Agent::new("sales", "Use lookup", "fixture").with_policy(replacement_policy),
        provider: provider.clone(),
        tools: vec![tool],
    });
    let sales_policy = &mut c
        .agents
        .iter_mut()
        .find(|registration| registration.key() == "sales")
        .unwrap()
        .agent_mut()
        .policy;
    sales_policy.short_term_messages = 8;
    sales_policy.tool_history.redactor = Some(Arc::new(|exchange| {
        exchange.arguments["private_token"] = json!("[redacted]");
    }));
    let n = Node {
        id: "persist".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::Remember {
            agent: "sales".into(),
        })),
        input: Input::Root,
        output: Contract::typed::<Value>(),
        next: Transition::End,
        effect: Effect::Idempotent,
        reviewer: Some("reviewer".into()),
    };
    c.workflows.push((
        "persist".into(),
        Graph {
            id: "persist".into(),
            version: "1".into(),
            start: "persist".into(),
            nodes: BTreeMap::from([("persist".into(), n)]),
            input: Contract::typed::<Value>(),
            output: Contract::typed::<Value>(),
            max_steps: 2,
        },
    ));
    let app = Application::from_config(c).unwrap();
    let caller = VerifiedCaller::new("customer-owner").unwrap();
    let first = app
        .dispatch(event("sales", "web", "first", "same-thread"), &caller, None)
        .unwrap();
    app.dispatch(
        event("sales", "web", "second", "same-thread"),
        &caller,
        None,
    )
    .unwrap();
    let (_, detail) = app.studio_trace(&caller, &first.run.id).unwrap();
    let attempt = &detail["flow"]["visits"][0]["attempts"][0];
    assert!(attempt["span_id"].is_string());
    let turn = &attempt["loops"][0]["iterations"][0];
    assert!(turn["span_ids"][0].is_string());
    assert_eq!(turn["tools"][0]["name"], "lookup");
    assert!(turn["tools"][0]["span_id"].is_string());
    assert!(!detail.to_string().contains("do-not-retain"));
    let seen = provider.seen.lock().unwrap();
    let later: Value = serde_json::from_str(&seen[2].last().unwrap().text_content()).unwrap();
    let pair = later["history"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["kind"] == "tool")
        .unwrap();
    assert_eq!(pair["exchange"]["tool"], json!("lookup"));
    assert_eq!(
        pair["exchange"]["arguments"]["private_token"],
        json!("[redacted]")
    );
    assert_eq!(pair["exchange"]["result"]["tier"], json!("business"));
    assert!(!later.to_string().contains("do-not-retain"));
    drop(seen);
    let current = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(app.recall(&caller, "sales", current).unwrap().is_empty());
    assert!(
        app.conversation(
            &VerifiedCaller::new("other").unwrap(),
            first.conversation.as_ref().unwrap()
        )
        .is_err()
    );
    let input = json!({"id":"selected-fact","content":"Acme requires 30 seats"});
    let context = Invocation {
        caller: caller.id().into(),
        user_id: Some(app.ensure_user(&caller).unwrap().user_id),
        ..Invocation::default()
    };
    let paused = app
        .run_workflow("persist", "remember", input.clone(), context.clone())
        .unwrap();
    assert_eq!(paused.status, RunStatus::WaitingForApproval);
    assert!(app.recall(&caller, "sales", current).unwrap().is_empty());
    app.decide(
        "remember",
        paused.steps.keys().next().unwrap(),
        &VerifiedCaller::new("reviewer").unwrap(),
        true,
    )
    .unwrap();
    assert_eq!(
        app.run_workflow("persist", "remember", input, context)
            .unwrap()
            .status,
        RunStatus::Succeeded
    );
    let saved = app.recall(&caller, "sales", current).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].content, "Acme requires 30 seats");
    assert!(app.recall(&caller, "hr", current).unwrap().is_empty());
}

#[tokio::test]
async fn failed_agent_retry_keeps_distinct_tool_exchanges_and_completed_replay_is_idempotent() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    #[derive(serde::Deserialize)]
    struct Lookup {
        customer: String,
        private_token: String,
    }
    let tool = Arc::new(agent360_core::TypedTool::new(
        agent360_core::ToolDefinition {
            name: "lookup".into(),
            description: "retry fixture".into(),
            input_schema: json!({}),
        },
        move |input: Lookup| {
            let _ = &input.private_token;
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(agent360_core::Error("temporary read failure".into()));
            }
            Ok(input.customer)
        },
    ));
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    let replacement_policy = c
        .agents
        .iter()
        .find(|registration| registration.key() == "sales")
        .unwrap()
        .agent()
        .policy
        .clone();
    c.agents
        .retain(|a| !matches!(a,AgentRegistration::Owned{key,..} if key=="sales"));
    c.agents.push(AgentRegistration::Owned {
        key: "sales".into(),
        agent: Agent::new("sales", "Lookup", "fixture").with_policy(replacement_policy),
        provider: Arc::new(ToolProvider::default()),
        tools: vec![tool],
    });
    c.runtime
        .source_defaults
        .insert("model/sales".into(), json!({"model":"fixture"}));
    let app = Arc::new(Application::from_config(c).unwrap());
    let caller = VerifiedCaller::new("retry-owner").unwrap();
    let incoming = event("sales", "web", "retry-event", "retry-thread");
    let capture = signals();
    let failed = app.dispatch(incoming.clone(), &caller, None).unwrap();
    let (trace, record) = app.studio_trace(&caller, &failed.run.id).unwrap();
    let trace = trace.unwrap();
    assert_eq!(record["release"], "release-1");
    assert_eq!(record["generation"], 0);
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let reply = router
        .oneshot(
            Request::builder()
                .uri(format!("/v1/admin/runs/{}/trace", failed.run.id))
                .header("authorization", "Bearer retry")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&to_bytes(reply.into_body(), usize::MAX).await.unwrap()).unwrap();
    let path = failed
        .run
        .events
        .iter()
        .find(|e| e.status == "attempt_failed")
        .unwrap()
        .step
        .clone();
    assert_eq!(body["steps"][&path]["version"], "1", "{body}");
    assert_eq!(body["generation"], 0);
    assert_eq!(
        record["generation"],
        json!(failed.run.context.config_generation)
    );
    assert!(
        failed
            .run
            .events
            .iter()
            .any(|e| e.step.ends_with(":answer"))
    );
    assert!(
        capture
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.context.trace_id == trace.trace_id
                && s.operation == telemetry::TOOL
                && s.outcome == telemetry::FAILURE)
    );
    assert_eq!(failed.run.status, RunStatus::Failed);
    let done = app.dispatch(incoming.clone(), &caller, None).unwrap();
    assert_eq!(done.run.status, RunStatus::Succeeded);
    assert_eq!(
        app.studio_trace(&caller, &done.run.id).unwrap().0.unwrap(),
        trace
    );
    let conversation = app
        .conversation(&caller, done.conversation.as_ref().unwrap())
        .unwrap();
    let tools: Vec<_> = conversation
        .history
        .iter()
        .filter_map(|h| match h {
            agent360_application::ConversationHistory::Tool {
                id,
                attempt,
                exchange,
                ..
            } => Some((id, attempt, exchange)),
            _ => None,
        })
        .collect();
    assert_eq!(tools.len(), 2);
    assert_ne!(tools[0].0, tools[1].0);
    assert_eq!((*tools[0].1, *tools[1].1), (1, 2));
    assert_eq!(tools[0].2.error.as_deref(), Some("temporary read failure"));
    assert!(tools[1].2.result.is_some());
    app.dispatch(incoming, &caller, None).unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 2);
    let replay = app
        .conversation(&caller, done.conversation.as_ref().unwrap())
        .unwrap();
    assert_eq!(replay.history.len(), conversation.history.len());
}

#[test]
#[ignore = "requires AGENT360_TEST_POSTGRES pointing to a disposable test database"]
fn postgres_reopen_users_memory_and_approval_continuation() {
    use agent360_storage::PostgresStore;
    let url = std::env::var("AGENT360_TEST_POSTGRES").expect("set AGENT360_TEST_POSTGRES");
    let application = format!(
        "postgres-test-{}",
        telemetry::TraceContext::fresh().trace_id
    );
    let caller = VerifiedCaller::new("pg-owner").unwrap();
    let reviewer = VerifiedCaller::new("reviewer").unwrap();
    let incoming = event("sales", "web", "pg-event", "pg-thread");
    let build = || {
        let store = Arc::new(PostgresStore::connect_local(&url).unwrap());
        let mut c = config(store.clone(), Arc::new(Provider::default()));
        c.runtime.application = application.clone();
        c.conversation_store = Some(store.clone());
        c.memory_store = Some(store);
        c.workflows
            .iter_mut()
            .find(|(k, _)| k == "sales-flow")
            .unwrap()
            .1
            .nodes
            .get_mut("answer")
            .unwrap()
            .reviewer = Some("reviewer".into());
        Application::from_config(c).unwrap()
    };
    let (paused, user_id) = {
        let app = build();
        let user = app.ensure_user(&caller).unwrap();
        app.bind_surface_user(&caller, "slack", "pg-workspace", "U1")
            .unwrap();
        app.remember(&caller, "sales", "selected", "Persisted fact", 10)
            .unwrap();
        let paused = app.dispatch(incoming.clone(), &caller, None).unwrap();
        assert_eq!(paused.run.status, RunStatus::WaitingForApproval);
        (paused, user.user_id)
    };
    let app = build();
    assert_eq!(app.ensure_user(&caller).unwrap().user_id, user_id);
    assert_eq!(
        app.resolve_surface_user("slack", "pg-workspace", "U1")
            .unwrap()
            .id(),
        caller.id()
    );
    assert_eq!(app.recall(&caller, "sales", 11).unwrap().len(), 1);
    app.decide(
        &paused.run.id,
        paused.run.steps.keys().next().unwrap(),
        &reviewer,
        true,
    )
    .unwrap();
    let done = app.dispatch(incoming, &caller, None).unwrap();
    assert_eq!(done.run.status, RunStatus::Succeeded);
    assert_eq!(done.run.context.user_id, Some(user_id));
    assert!(
        done.run
            .steps
            .values()
            .all(|s| !s.attempt_history.is_empty())
    );
}

struct RouterModel;
impl ModelProvider for RouterModel {
    fn complete(&self, request: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        assert!(
            request.messages[0]
                .text_content()
                .contains("Supervisor personality")
        );
        Ok(ModelResponse::text(
            "fixture",
            json!({"target":"sales","context":"selected sales context"}).to_string(),
        ))
    }
}
#[test]
fn supervisors_router_graph_policy_and_direct_specialist_turns_keep_authorship() {
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.providers
        .push(("router-model".into(), Arc::new(RouterModel)));
    for key in ["supervisor", "graph-supervisor"] {
        c.agents.push(AgentRegistration::Owned {
            key: key.into(),
            agent: Agent::new(key, "Supervisor personality", "fixture"),
            provider: Arc::new(Provider::default()),
            tools: vec![],
        });
        c.workflows
            .push((format!("{key}-entry"), flow(&format!("{key}-entry"), key)));
        c.triggered_workflows.push(TriggeredWorkflow {
            trigger: "user-message".into(),
            target: Some(key.into()),
            workflow: format!("{key}-entry"),
            translate: Ok,
        });
    }
    c.agents
        .iter_mut()
        .find(|registration| registration.key() == "supervisor")
        .unwrap()
        .agent_mut()
        .policy = AgentPolicy {
        surfaces: BTreeSet::from(["web".into()]),
        allowed_subagents: BTreeSet::from(["sales".into()]),
        strategy: AgentStrategy::Router {
            provider: "router-model".into(),
            model: "one-call".into(),
        },
        ..AgentPolicy::default()
    };
    let n = Node {
        id: "delegate".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::Delegate {
            parent: "graph-supervisor".into(),
            target: "hr".into(),
        })),
        input: Input::Root,
        output: Contract::typed::<String>(),
        next: Transition::End,
        effect: Effect::Pure,
        reviewer: None,
    };
    c.workflows.push((
        "custom-agent-loop".into(),
        Graph {
            id: "custom-agent-loop".into(),
            version: "1".into(),
            start: "delegate".into(),
            nodes: BTreeMap::from([("delegate".into(), n)]),
            input: Contract::typed::<String>(),
            output: Contract::typed::<String>(),
            max_steps: 4,
        },
    ));
    c.agents
        .iter_mut()
        .find(|registration| registration.key() == "graph-supervisor")
        .unwrap()
        .agent_mut()
        .policy = AgentPolicy {
        surfaces: BTreeSet::from(["web".into()]),
        allowed_subagents: BTreeSet::from(["hr".into()]),
        strategy: AgentStrategy::Workflow {
            key: "custom-agent-loop".into(),
        },
        ..AgentPolicy::default()
    };
    let app = Application::from_config(c).unwrap();
    let caller = VerifiedCaller::new("supervisor-owner").unwrap();
    let routed = app
        .dispatch(
            event("supervisor", "web", "router", "supervisor-thread"),
            &caller,
            None,
        )
        .unwrap();
    assert_eq!(routed.run.status, RunStatus::Succeeded);
    assert!(
        routed
            .messages
            .iter()
            .any(|m| m.author == "sales" && m.target == "supervisor")
    );
    assert!(!routed.messages.iter().any(|m| m.author == "supervisor"));
    let graph = app
        .dispatch(
            event("graph-supervisor", "web", "graph", "graph-thread"),
            &caller,
            None,
        )
        .unwrap();
    assert_eq!(graph.run.status, RunStatus::Succeeded);
    assert!(
        graph
            .messages
            .iter()
            .any(|m| m.author == "hr" && m.target == "graph-supervisor" && m.parent_step.is_some())
    );
    let direct = app
        .dispatch(
            event("sales", "web", "direct-specialist", "sales-own-thread"),
            &caller,
            None,
        )
        .unwrap();
    assert_eq!(direct.run.status, RunStatus::Succeeded);
    assert!(
        direct
            .messages
            .iter()
            .any(|m| m.author == "sales" && m.target == "sales")
    );
    assert!(
        app.call(
            &ComponentCall::Delegate {
                parent: "supervisor".into(),
                target: "hr".into()
            },
            json!("not allowed"),
            &Invocation::default()
        )
        .is_err()
    );
}

#[test]
fn queued_delivery_recovers_after_reopen_without_executing_at_ack_time() {
    let path = std::env::temp_dir().join(format!(
        "agent360-queued-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    let provider = Arc::new(Provider::default());
    let build = || {
        let store = Arc::new(SqliteStore::open(&path).unwrap());
        let mut c = config(store.clone(), provider.clone());
        c.conversation_store = Some(store);
        Application::from_config(c).unwrap()
    };
    let caller = VerifiedCaller::new("queue-owner").unwrap();
    let incoming = event("sales", "web", "queue-event", "queue-thread");
    let id = {
        let app = build();
        let queued = app.enqueue_event(incoming.clone(), &caller, None).unwrap();
        assert_eq!(queued.run.status, RunStatus::Queued);
        assert!(provider.seen.lock().unwrap().is_empty());
        queued.run.id
    };
    let app = build();
    let recovered = app.resume_pending().unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(app.graph_run(&id).unwrap().status, RunStatus::Succeeded);
    assert_eq!(provider.seen.lock().unwrap().len(), 1);
    app.dispatch(incoming, &caller, None).unwrap();
    assert_eq!(provider.seen.lock().unwrap().len(), 1);
    drop(app);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn signed_slack_http_challenge_ingress_and_transport_selection() {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha256;
    let provider = Arc::new(Provider::default());
    let mut app_config = config(Arc::new(MemoryRunStore::default()), provider.clone());
    app_config
        .workflows
        .iter_mut()
        .find(|(key, _)| key == "sales-flow")
        .unwrap()
        .1
        .nodes
        .get_mut("answer")
        .unwrap()
        .reviewer = Some("http-caller".into());
    let app = Arc::new(Application::from_config(app_config).unwrap());
    for (principal, external) in [("http-caller", "user"), ("other-reviewer", "other")] {
        app.bind_surface_user(
            &VerifiedCaller::new(principal).unwrap(),
            "slack",
            "team",
            external,
        )
        .unwrap();
    }
    let delivery = Arc::new(Delivery::default());
    let settings = http::HttpSettings {
        slack: Some(
            http::SlackIngressSettings::http_events(
                "slack",
                "sales",
                "fixture-signing-secret",
                delivery.clone(),
            )
            .unwrap(),
        ),
        ..http::HttpSettings::default()
    };
    let router = http::router(app.clone(), Arc::new(Identity), settings).unwrap();
    let signed = |route: &str, body: String, content_type: &str, valid: bool| {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();
        let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture-signing-secret").unwrap();
        mac.update(format!("v0:{timestamp}:").as_bytes());
        mac.update(body.as_bytes());
        let hex: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Request::builder()
            .method("POST")
            .uri(route)
            .header("content-type", content_type)
            .header("x-slack-request-timestamp", timestamp)
            .header("x-slack-signature", format!("v0={hex}"))
            .body(Body::from(if valid { body } else { "tampered".into() }))
            .unwrap()
    };
    let request = |route: &str, body: &Value, valid| {
        signed(route, body.to_string(), "application/json", valid)
    };
    let challenge = json!({"type":"url_verification","challenge":"verified-fixture"});
    let route = "/v1/slack/slack/agents/sales/events";
    let response = router
        .clone()
        .oneshot(request(route, &challenge, true))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        serde_json::from_slice::<Value>(&to_bytes(response.into_body(), 4096).await.unwrap())
            .unwrap()["challenge"],
        "verified-fixture"
    );
    assert_eq!(
        router
            .clone()
            .oneshot(request(route, &challenge, false))
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        router
            .clone()
            .oneshot(request(
                "/v1/slack/slack/agents/sales/socket-events",
                &challenge,
                true
            ))
            .await
            .unwrap()
            .status(),
        404
    );
    let unlinked = json!({
        "type": "event_callback", "team_id": "team", "event_id": "unlinked-event",
        "event": {"type":"message","user":"unknown","channel":"D123","ts":"0.9","text":"probe"}
    });
    for valid in [false, true] {
        let response = router
            .clone()
            .oneshot(request(route, &unlinked, valid))
            .await
            .unwrap();
        assert!(!response.status().is_success());
        let stages = std::mem::take(&mut *delivery.1.lock().unwrap());
        if valid {
            assert_eq!(
                stages,
                vec![SlackAdmission::VerifyingMember, SlackAdmission::Unlinked]
            );
        } else {
            assert!(stages.is_empty());
        }
    }
    assert!(provider.seen.lock().unwrap().is_empty());
    let message = json!({"type":"event_callback","team_id":"team","event_id":"signed-event","event":{"type":"message","user":"user","channel":"channel","ts":"1.0","text":"signed fixture"}});
    let response = router
        .clone()
        .oneshot(request(route, &message, true))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let response: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
    let run_id = response["run_id"].as_str().unwrap();
    assert_eq!(response["status"], "queued");
    assert_eq!(
        *delivery.1.lock().unwrap(),
        vec![SlackAdmission::VerifyingMember, SlackAdmission::Accepted]
    );
    for _ in 0..100 {
        if app.graph_run(run_id).unwrap().status == RunStatus::WaitingForApproval {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let paused = app.graph_run(run_id).unwrap();
    assert_eq!(paused.status, RunStatus::WaitingForApproval);
    assert!(provider.seen.lock().unwrap().is_empty());
    let step = paused.steps.keys().next().unwrap();
    let action = |actor: &str| {
        let payload = json!({"type":"block_actions","team":{"id":"team"},"user":{"id":actor},
            "actions":[{"action_id":"agent360.approve","value":json!({"run_id":run_id,"step":step}).to_string()}]});
        let form = serde_urlencoded::to_string([("payload", payload.to_string())]).unwrap();
        signed(
            "/v1/slack/slack/interactivity",
            form,
            "application/x-www-form-urlencoded",
            true,
        )
    };
    assert_eq!(
        router
            .clone()
            .oneshot(action("other"))
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        router
            .clone()
            .oneshot(action("user"))
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        router
            .clone()
            .oneshot(action("user"))
            .await
            .unwrap()
            .status(),
        200
    );
    for _ in 0..100 {
        if app.graph_run(run_id).unwrap().status == RunStatus::Succeeded {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(app.graph_run(run_id).unwrap().status, RunStatus::Succeeded);
    assert_eq!(provider.seen.lock().unwrap().len(), 1);
    let duplicate = router
        .oneshot(request(route, &message, true))
        .await
        .unwrap();
    assert_eq!(duplicate.status(), 200);
    let duplicate: Value =
        serde_json::from_slice(&to_bytes(duplicate.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(duplicate["run_id"], run_id);
}

#[tokio::test]
async fn slack_manifest_uses_authorized_agent_metadata_and_concrete_transport() {
    use agent360_adapters::incoming::api::slack_manifest::SlackManifestConfig;
    let mut config = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    for agent in &mut config.agents {
        if let AgentRegistration::Owned { key, agent, .. } = agent
            && key == "sales"
        {
            agent.name = "Sales Guide".into();
            agent.description = Some("Helps qualify leads.".into());
            agent.instructions = "Private internal instructions".into();
        }
    }
    config
        .agents
        .iter_mut()
        .find(|registration| registration.key() == "hr")
        .unwrap()
        .agent_mut()
        .policy
        .surfaces
        .remove("slack");
    let app = Arc::new(Application::from_config(config).unwrap());
    let router = |manifest| {
        http::router(
            app.clone(),
            Arc::new(Identity),
            http::HttpSettings {
                slack_manifest: manifest,
                ..http::HttpSettings::default()
            },
        )
        .unwrap()
    };
    let request = |agent, token| {
        Request::builder()
            .uri(format!("/v1/agents/{agent}/slack/manifest"))
            .header("host", "different.example.com")
            .header("authorization", token)
            .body(Body::empty())
            .unwrap()
    };

    let http = router(Some(
        SlackManifestConfig::http_events("slack", "sales", "https://callbacks.example.com")
            .unwrap(),
    ));
    for (key, token, status) in [
        ("sales", "bad", 401),
        ("unknown", "Bearer fixture", 404),
        ("hr", "Bearer fixture", 404),
    ] {
        assert_eq!(
            http.clone()
                .oneshot(request(key, token))
                .await
                .unwrap()
                .status(),
            status
        );
    }
    assert_eq!(
        router(None)
            .oneshot(request("sales", "Bearer fixture"))
            .await
            .unwrap()
            .status(),
        503
    );
    let response = http
        .oneshot(request("sales", "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body = to_bytes(response.into_body(), 10_000).await.unwrap();
    let manifest: Value = serde_json::from_slice(&body).unwrap();
    assert!(!String::from_utf8_lossy(&body).contains("Private internal instructions"));
    assert_eq!(manifest["display_information"]["name"], "Sales Guide");
    assert_eq!(
        manifest["display_information"]["description"],
        "Helps qualify leads."
    );
    assert_eq!(
        manifest["oauth_config"]["scopes"]["bot"],
        json!(["im:history", "chat:write", "assistant:write"])
    );
    assert_eq!(
        manifest["features"]["agent_view"]["agent_description"],
        "Helps qualify leads."
    );
    assert_eq!(
        manifest["features"]["app_home"]["agent_tasks_enabled"],
        false
    );
    assert!(manifest["features"].get("assistant_view").is_none());
    assert_eq!(
        manifest["settings"]["event_subscriptions"]["bot_events"],
        json!(["message.im", "agent_session_stopped"])
    );
    assert_eq!(
        manifest["settings"]["event_subscriptions"]["request_url"],
        "https://callbacks.example.com/v1/slack/slack/agents/sales/events"
    );
    assert_eq!(
        manifest["settings"]["interactivity"]["request_url"],
        "https://callbacks.example.com/v1/slack/slack/interactivity"
    );
    assert_eq!(manifest["settings"]["socket_mode_enabled"], false);

    let socket = router(Some(SlackManifestConfig::socket_mode("slack", "sales")));
    let response = socket
        .oneshot(request("sales", "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let manifest: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 10_000).await.unwrap()).unwrap();
    assert_eq!(manifest["settings"]["socket_mode_enabled"], true);
    assert_eq!(manifest["settings"]["interactivity"]["is_enabled"], true);
    assert!(
        manifest["settings"]["event_subscriptions"]
            .get("request_url")
            .is_none()
    );
    assert!(
        manifest["settings"]["interactivity"]
            .get("request_url")
            .is_none()
    );
}

#[tokio::test]
async fn agent_connections_generate_distinct_manifests_per_agent_and_application() {
    use agent360_adapters::incoming::api::slack_connection::{
        SlackConnection, SlackConnectionMode, SlackConnections,
    };
    async fn run_api(
        application: &str,
        origin: &str,
    ) -> (std::net::SocketAddr, tokio::task::JoinHandle<Result<()>>) {
        let store = Arc::new(MemoryRunStore::default());
        let provider = Arc::new(Provider::default());
        let mut app = config(store.clone(), provider.clone());
        app.runtime.application = application.into();
        app.surfaces.push(("hr-slack".into(), ChatSurface::Slack));
        app.agents
            .iter_mut()
            .find(|registration| registration.key() == "hr")
            .unwrap()
            .agent_mut()
            .policy
            .surfaces
            .insert("hr-slack".into());
        app.agents.push(AgentRegistration::Owned {
            key: "support".into(),
            agent: Agent::new("Support", "Support", "fixture").with_policy(AgentPolicy {
                surfaces: BTreeSet::from(["slack".into()]),
                ..AgentPolicy::default()
            }),
            provider,
            tools: vec![],
        });
        app.workflows
            .push(("support-flow".into(), flow("support-flow", "support")));
        app.register_agent_message_workflow("support", "support-flow");
        let app = Application::from_config(app).unwrap();
        let mut sales = SlackConnection::new("slack", SlackConnectionMode::HttpEvents);
        sales.preview = true;
        sales.public_base_url = Some(origin.into());
        let mut hr = SlackConnection::new("hr-slack", SlackConnectionMode::SocketMode);
        hr.preview = true;
        let mut connections = SlackConnections::default();
        connections.add_agent("sales", sales).unwrap();
        connections.add_agent("hr", hr).unwrap();
        let addr = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let api = http::ApiConfig::new(addr, Arc::new(Identity))
            .with_slack_connections(connections, store);
        (
            addr,
            tokio::spawn(async move { agent360_application::ApiAdapter::start(api, app).await }),
        )
    }
    async fn fetch_manifest(addr: std::net::SocketAddr, agent: &str) -> Value {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/agents/{agent}/slack/manifest");
        for _ in 0..100 {
            if let Ok(response) = client.get(&url).bearer_auth("fixture").send().await {
                assert_eq!(response.status(), 200);
                return response.json().await.unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("preview API did not start");
    }
    let (first, task_a) = run_api("first-app", "https://first.example.com").await;
    let sales = fetch_manifest(first, "sales").await;
    let support = reqwest::Client::new()
        .get(format!("http://{first}/v1/agents/support/slack/manifest"))
        .bearer_auth("fixture")
        .send()
        .await
        .unwrap();
    assert_eq!(support.status(), 404);
    let hr = fetch_manifest(first, "hr").await;
    assert_eq!(hr["display_information"]["name"], "hr");
    assert_eq!(hr["settings"]["socket_mode_enabled"], true);
    assert!(
        hr["settings"]["event_subscriptions"]
            .get("request_url")
            .is_none()
    );
    assert_eq!(
        sales["settings"]["event_subscriptions"]["request_url"],
        "https://first.example.com/v1/slack/slack/agents/sales/events"
    );
    let (second, task_b) = run_api("second-app", "https://second.example.com").await;
    let other = fetch_manifest(second, "sales").await;
    assert_eq!(
        other["settings"]["event_subscriptions"]["request_url"],
        "https://second.example.com/v1/slack/slack/agents/sales/events"
    );
    let first_prefix = SlackConnection::environment_prefix("first-app", "sales").unwrap();
    assert_ne!(
        first_prefix,
        SlackConnection::environment_prefix("second-app", "sales").unwrap()
    );
    task_a.abort();
    task_b.abort();
}

struct InvalidRouter(ModelResponse);
impl ModelProvider for InvalidRouter {
    fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        Ok(self.0.clone())
    }
}
#[test]
fn router_rejects_pending_calls_truncation_refusal_and_malformed_answers_before_dispatch() {
    use agent360_core::FinishReason;
    let mut truncated = ModelResponse::text("fixture", r#"{"target":"sales","context":"bad"}"#);
    truncated.finish_reason = FinishReason::Length;
    let mut refused = truncated.clone();
    refused.finish_reason = FinishReason::Refused;
    for response in [
        ModelResponse::tool_call("fixture", "a", "echo", json!({})),
        truncated,
        refused,
        ModelResponse::text("fixture", "not json"),
    ] {
        let specialist = Arc::new(Provider::default());
        let mut c = config(Arc::new(MemoryRunStore::default()), specialist.clone());
        c.providers
            .push(("router".into(), Arc::new(InvalidRouter(response))));
        c.agents
            .iter_mut()
            .find(|a| a.key() == "hr")
            .unwrap()
            .agent_mut()
            .policy = AgentPolicy {
            surfaces: BTreeSet::from(["web".into()]),
            allowed_subagents: BTreeSet::from(["sales".into()]),
            strategy: AgentStrategy::Router {
                provider: "router".into(),
                model: "fixture".into(),
            },
            ..Default::default()
        };
        let app = Application::from_config(c).unwrap();
        let result = app.dispatch(
            event("hr", "web", "invalid-route", "invalid-route-thread"),
            &VerifiedCaller::new("owner").unwrap(),
            None,
        );
        if let Ok(result) = result {
            assert_eq!(result.run.status, RunStatus::Failed);
        }
        assert!(specialist.seen.lock().unwrap().is_empty());
    }
}

struct SlowStatusModel(Arc<(Mutex<bool>, std::sync::Condvar)>);
impl ModelProvider for SlowStatusModel {
    fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        let (lock, ready) = &*self.0;
        let guard = lock.lock().unwrap();
        let (_guard, timeout) = ready
            .wait_timeout_while(guard, std::time::Duration::from_secs(3), |done| !*done)
            .unwrap();
        if timeout.timed_out() {
            return Err(agent360_core::ProviderError::new(
                "fixture",
                agent360_core::ProviderErrorKind::Timeout,
            ));
        }
        Ok(ModelResponse::text("fixture", "Final answer"))
    }
}
#[tokio::test]
async fn live_chat_status_arrives_before_model_completion_and_precedes_final_result() {
    use futures_util::StreamExt;
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let model = Arc::new(SlowStatusModel(gate.clone()));
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    let AgentRegistration::Owned { provider, .. } = &mut c.agents[0] else {
        panic!("owned fixture")
    };
    *provider = model;
    let app = Arc::new(Application::from_config(c).unwrap());
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let response=router.oneshot(Request::builder().method("POST").uri("/v1/agents/sales/chat/stream").header("content-type","application/json").header("authorization","Bearer fixture").body(Body::from(json!({"event_id":"progress-test","thread":"progress-thread","content":"private prompt"}).to_string())).unwrap()).await.unwrap();
    assert_eq!(response.status(), 200);
    let mut body = response.into_body().into_data_stream();
    let mut text = String::new();
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        while !text.contains("event: agent_status") || !text.contains("event: run") {
            text.push_str(std::str::from_utf8(&body.next().await.unwrap().unwrap()).unwrap());
        }
    })
    .await
    .unwrap();
    assert!(text.contains("Working on your request"));
    assert!(!text.contains("event: result"));
    {
        let (lock, ready) = &*gate;
        *lock.lock().unwrap() = true;
        ready.notify_all();
    }
    while let Some(chunk) = body.next().await {
        text.push_str(std::str::from_utf8(&chunk.unwrap()).unwrap());
    }
    assert!(text.find("\"phase\":\"completed\"").unwrap() < text.find("event: result").unwrap());
    assert!(text.contains("Final answer"));
    assert!(text.contains("event: run"));
    assert!(text.contains("\"run_id\""));
    // Status frames themselves contain neither the prompt nor the final answer.
    for frame in text
        .split("\n\n")
        .filter(|f| f.contains("event: agent_status"))
    {
        assert!(!frame.contains("private prompt"));
        assert!(!frame.contains("Final answer"));
        if frame.contains("\"phase\":\"completed\"") {
            assert!(frame.contains("\"active\":false"));
        } else {
            assert!(frame.contains("\"active\":true"));
        }
    }
}

#[derive(Default)]
struct StatusCapture(Mutex<Vec<agent360_core::AgentProgress>>);
impl agent360_core::ProgressSink for StatusCapture {
    fn emit(&self, e: agent360_core::AgentProgress) {
        self.0.lock().unwrap().push(e);
    }
}
#[test]
fn enqueued_workflow_restores_the_live_observer_instead_of_losing_status_at_storage() {
    let app = Application::from_config(config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    ))
    .unwrap();
    let caller = VerifiedCaller::new("status-owner").unwrap();
    let event = event("sales", "web", "queued-progress", "queued-progress-thread");
    app.enqueue_event(event.clone(), &caller, None).unwrap();
    let capture = Arc::new(StatusCapture::default());
    let result = app
        .dispatch_with_progress(event, &caller, None, capture.clone())
        .unwrap();
    assert_eq!(result.run.status, RunStatus::Succeeded);
    let statuses = capture.0.lock().unwrap();
    assert_eq!(
        statuses.first().unwrap().phase,
        agent360_core::AgentPhase::Started
    );
    assert_eq!(
        statuses.last().unwrap().phase,
        agent360_core::AgentPhase::Completed
    );
}
#[tokio::test]
async fn disconnecting_status_stream_does_not_cancel_execution() {
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    let AgentRegistration::Owned { provider, .. } = &mut c.agents[0] else {
        panic!("owned fixture")
    };
    *provider = Arc::new(SlowStatusModel(gate.clone()));
    let app = Arc::new(Application::from_config(c).unwrap());
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let event = event(
        "sales",
        "web",
        "disconnected-progress",
        "disconnected-thread",
    );
    let response=router.oneshot(Request::builder().method("POST").uri("/v1/agents/sales/chat/stream").header("content-type","application/json").header("authorization","Bearer fixture").body(Body::from(json!({"event_id":event.event_id,"thread":event.thread,"content":event.payload}).to_string())).unwrap()).await.unwrap();
    drop(response);
    {
        let (lock, ready) = &*gate;
        *lock.lock().unwrap() = true;
        ready.notify_all();
    }
    let caller = VerifiedCaller::new("http-caller").unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if app
                .delivery_run(&event, &caller)
                .unwrap()
                .is_some_and(|r| r.status == RunStatus::Succeeded)
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn cancellation_endpoint_checks_owner_and_keeps_cancelled_runs_terminal() {
    let store = Arc::new(MemoryRunStore::default());
    let provider = Arc::new(Provider::default());
    let app = Arc::new(Application::from_config(config(store.clone(), provider.clone())).unwrap());
    app.enqueue_workflow(
        "sales-flow",
        "cancel-api",
        json!("input"),
        Invocation {
            caller: "http-caller".into(),
            ..Invocation::default()
        },
    )
    .unwrap();
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let request = |token: &str| {
        Request::builder()
            .method("POST")
            .uri("/v1/runs/cancel-api/cancel")
            .header("authorization", token)
            .body(Body::empty())
            .unwrap()
    };
    assert!(
        !router
            .clone()
            .oneshot(request("Bearer other"))
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert_eq!(
        app.graph_run("cancel-api").unwrap().status,
        RunStatus::Queued
    );
    assert!(
        store
            .load("run_cancellation:platform-test", "cancel-api")
            .unwrap()
            .is_none()
    );
    assert!(
        router
            .clone()
            .oneshot(request("Bearer fixture"))
            .await
            .unwrap()
            .status()
            .is_success()
    );
    let run = app.graph_run("cancel-api").unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert_eq!(run.stop_reason, Some(agent360_core::StopReason::Cancelled));
    assert_eq!(
        app.resume_workflow("cancel-api").unwrap().events.len(),
        run.events.len()
    );
    assert!(provider.seen.lock().unwrap().is_empty());
    assert!(
        router
            .oneshot(request("Bearer fixture"))
            .await
            .unwrap()
            .status()
            .is_success()
    );
}

#[tokio::test]
async fn active_model_observes_same_process_api_cancellation() {
    let capture = signals();
    struct Waiting(Mutex<Option<std::sync::mpsc::Sender<()>>>);
    impl ModelProvider for Waiting {
        fn complete(&self, r: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
            self.0.lock().unwrap().take().unwrap().send(()).unwrap();
            let start = std::time::Instant::now();
            loop {
                if r.control.as_ref().unwrap().check().is_err() {
                    return Err(agent360_core::ProviderError::new(
                        "fixture",
                        agent360_core::ProviderErrorKind::Cancelled,
                    ));
                }
                assert!(
                    start.elapsed() < std::time::Duration::from_secs(3),
                    "cancellation did not reach model"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    let (started, received) = std::sync::mpsc::channel();
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.workflows[0].1.nodes.get_mut("answer").unwrap().task =
        Arc::new(CallTask(ComponentCall::Workflow {
            key: "inner".into(),
        }));
    c.workflows.push(("inner".into(), flow("inner", "sales")));
    let AgentRegistration::Owned { provider, .. } = &mut c.agents[0] else {
        panic!("owned agent")
    };
    *provider = Arc::new(Waiting(Mutex::new(Some(started))));
    let app = Arc::new(Application::from_config(c).unwrap());
    let e = event("sales", "web", "live-cancel", "thread");
    let incoming = e.clone();
    let executing = app.clone();
    let task = tokio::task::spawn_blocking(move || {
        executing.dispatch(incoming, &VerifiedCaller::new("http-caller").unwrap(), None)
    });
    tokio::task::spawn_blocking(move || {
        received
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
    })
    .await
    .unwrap();
    let run = app
        .delivery_run(&e, &VerifiedCaller::new("http-caller").unwrap())
        .unwrap()
        .unwrap();
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/v1/runs/{}/cancel", run.id))
                .header("authorization", "Bearer fixture")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(response.status().is_success());
    let result = tokio::time::timeout(std::time::Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(result.run.status, RunStatus::Cancelled);
    assert!(capture.0.lock().unwrap().iter().any(|s|s.run_id.as_ref()==Some(&result.run.id)&&s.outcome==telemetry::CANCELLED));
    assert!(result.messages.iter().all(|m| m.author == "http-caller"));
}

#[tokio::test]
async fn signed_slack_stop_targets_only_its_owner_thread_and_original_turns() {
    use agent360_adapters::slack::SlackWork;
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha256;
    #[derive(Default)]
    struct Queue {
        work: Mutex<Vec<SlackWork>>,
        targets: Mutex<BTreeMap<String, Vec<SlackWork>>>,
        cleared: Mutex<Vec<String>>,
    }
    impl SlackDelivery for Queue {
        fn pending_work(&self) -> Result<Vec<SlackWork>> {
            Ok(self.work.lock().unwrap().clone())
        }
        fn stop_targets(&self, id: &str, matching: Vec<SlackWork>) -> Result<Vec<SlackWork>> {
            Ok(self
                .targets
                .lock()
                .unwrap()
                .entry(id.into())
                .or_insert(matching)
                .clone())
        }
        fn clear_progress(&self, m: &SlackMessage) -> Result<()> {
            self.cleared.lock().unwrap().push(m.event_id.clone());
            Ok(())
        }
        fn deliver(&self, _: &str, _: &str, _: &Value, _: &str) -> Result<()> {
            panic!("Stop fixture must not send a message")
        }
    }
    let app = Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            Arc::new(Provider::default()),
        ))
        .unwrap(),
    );
    let caller = VerifiedCaller::new("http-caller").unwrap();
    app.bind_surface_user(&caller, "slack", "team", "U123")
        .unwrap();
    let queue = Arc::new(Queue::default());
    let add = |id: &str, thread: &str, ts: &str, user: &str| {
        app.enqueue_workflow(
            "sales-flow",
            id,
            json!("input"),
            Invocation {
                caller: "http-caller".into(),
                ..Invocation::default()
            },
        )
        .unwrap();
        queue.work.lock().unwrap().push(SlackWork {
            run_id: id.into(),
            surface: "slack".into(),
            trigger: "user-message".into(),
            message: SlackMessage {
                message_ts: Some(ts.into()),
                event_id: id.into(),
                team: "team".into(),
                external_user: user.into(),
                channel: "channel".into(),
                thread: thread.into(),
                agent: "sales".into(),
                content: json!("input"),
            },
        });
    };
    add("stop-this", "root", "100.000000", "U123");
    add("other-thread", "elsewhere", "100.000000", "U123");
    add("new-turn", "root", "300.000000", "U123");
    add("other-sender", "root", "100.000000", "OTHER");
    let settings = http::HttpSettings {
        slack: Some(
            http::SlackIngressSettings::http_events(
                "slack",
                "sales",
                "fixture-secret",
                queue.clone(),
            )
            .unwrap(),
        ),
        ..http::HttpSettings::default()
    };
    let router = http::router(app.clone(), Arc::new(Identity), settings).unwrap();
    let request = |user: &str, at: &str, valid: bool| {
        let body=json!({"type":"event_callback","team_id":"team","event_id":"stop-event","event":{"type":"agent_session_stopped","channel":"channel","thread_ts":"root","event_ts":at,"user":user}}).to_string();
        let time = agent360_core::unix_time_ms() / 1000;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture-secret").unwrap();
        mac.update(format!("v0:{time}:").as_bytes());
        mac.update(body.as_bytes());
        let signature: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Request::builder()
            .method("POST")
            .uri("/v1/slack/slack/agents/sales/events")
            .header("content-type", "application/json")
            .header("x-slack-request-timestamp", time.to_string())
            .header(
                "x-slack-signature",
                format!("v0={}", if valid { signature } else { "0".repeat(64) }),
            )
            .body(Body::from(body))
            .unwrap()
    };
    assert_eq!(
        router
            .clone()
            .oneshot(request("U123", "200.000000", false))
            .await
            .unwrap()
            .status(),
        401
    );
    assert!(
        !router
            .clone()
            .oneshot(request("UNKNOWN", "200.000000", true))
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert!(queue.targets.lock().unwrap().is_empty());
    assert!(
        router
            .clone()
            .oneshot(request("U123", "200.000000", true))
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert_eq!(
        app.graph_run("stop-this").unwrap().status,
        RunStatus::Cancelled
    );
    for id in ["other-thread", "new-turn", "other-sender"] {
        assert_eq!(app.graph_run(id).unwrap().status, RunStatus::Queued);
    }
    add("later-turn", "root", "400.000000", "U123");
    assert!(
        router
            .oneshot(request("U123", "500.000000", true))
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert_eq!(
        app.graph_run("later-turn").unwrap().status,
        RunStatus::Queued
    );
    assert_eq!(app.graph_run("new-turn").unwrap().status, RunStatus::Queued);
    for _ in 0..100 {
        if !queue.cleared.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(!queue.cleared.lock().unwrap().is_empty());
    assert!(
        queue
            .cleared
            .lock()
            .unwrap()
            .iter()
            .all(|id| id == "stop-this")
    );
}

#[test]
fn paused_runs_cancel_and_expired_approvals_do_not_resume_after_restart() {
    let store = Arc::new(MemoryRunStore::default());
    let provider = Arc::new(Provider::default());
    let mut c = config(store.clone(), provider.clone());
    c.workflows[0].1.nodes.get_mut("answer").unwrap().reviewer = Some("owner".into());
    let workflow = c.workflows[0].0.clone();
    let app = Application::from_config(c).unwrap();
    for id in ["paused-cancel", "paused-expired"] {
        let run = app
            .run_workflow(
                &workflow,
                id,
                json!("input"),
                Invocation {
                    caller: "owner".into(),
                    ..Invocation::default()
                },
            )
            .unwrap();
        assert_eq!(run.status, RunStatus::WaitingForApproval);
    }
    assert_eq!(
        app.cancel_run("paused-cancel", &VerifiedCaller::new("owner").unwrap())
            .unwrap()
            .status,
        RunStatus::Cancelled
    );
    assert!(
        app.decide(
            "paused-cancel",
            "main/0:answer",
            &VerifiedCaller::new("owner").unwrap(),
            true
        )
        .is_err()
    );
    // Simulate restart after elapsed wall time without making the test sleep.
    let saved = store
        .load("execution:platform-test", "paused-expired")
        .unwrap()
        .unwrap();
    let mut value = saved.value;
    value["context"]["deadline_unix_ms"] = json!(agent360_core::unix_time_ms().saturating_sub(1));
    store
        .compare_exchange(
            "execution:platform-test",
            "paused-expired",
            Some(saved.revision),
            value,
        )
        .unwrap();
    let mut c = config(store, provider.clone());
    c.workflows[0].1.nodes.get_mut("answer").unwrap().reviewer = Some("owner".into());
    let restarted = Application::from_config(c).unwrap();
    restarted.resume_pending().unwrap();
    let run = restarted.graph_run("paused-expired").unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert_eq!(
        run.stop_reason,
        Some(agent360_core::StopReason::DeadlineExceeded)
    );
    assert!(provider.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn fanout_api_and_cli_enforce_operator_scope_and_retry_one_child() {
    use agent360_adapters::{CliConfig, outgoing::fixture_delivery::FixtureDelivery};
    use agent360_core::{DeliveryOutcome, FanOutOptions};
    let store = Arc::new(MemoryRunStore::default());
    let sink = Arc::new(FixtureDelivery::new(store.clone(), "api-fanout").script(
        "test-user",
        vec![DeliveryOutcome::Retryable {
            message: "fixture failure".into(),
            retry_at_unix_ms: None,
        }],
    ));
    let mut c = config(store, Arc::new(Provider::default()));
    c.runtime.operators.insert("http-caller".into());
    c.runtime.linked_sources = true;
    c.delivery_sinks.push(("fixture".into(), sink.clone()));
    let send = Node {
        id: "send".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::Delivery {
            sink: "fixture".into(),
        })),
        input: Input::Root,
        output: Contract::typed::<Value>(),
        next: Transition::End,
        effect: Effect::Idempotent,
        reviewer: None,
    };
    c.workflows.push((
        "delivery-child".into(),
        Graph {
            id: "delivery-child".into(),
            version: "1".into(),
            start: "send".into(),
            nodes: BTreeMap::from([("send".into(), send)]),
            input: Contract::typed::<Value>(),
            output: Contract::typed::<Value>(),
            max_steps: 2,
        },
    ));
    let fan = Node {
        id: "fan".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::FanOut {
            workflow: "delivery-child".into(),
            options: FanOutOptions::default(),
        })),
        input: Input::Root,
        output: Contract::typed::<Value>(),
        next: Transition::End,
        effect: Effect::Idempotent,
        reviewer: None,
    };
    c.workflows.push((
        "batch".into(),
        Graph {
            id: "batch".into(),
            version: "1".into(),
            start: "fan".into(),
            nodes: BTreeMap::from([("fan".into(), fan)]),
            input: Contract::typed::<Value>(),
            output: Contract::typed::<Value>(),
            max_steps: 2,
        },
    ));
    let app = Arc::new(Application::from_config(c).unwrap());
    app.run_workflow("batch","api-batch",json!({"items":[{"key":"user","input":{"recipient":"test-user","content":"Basic test summary"}}]}),Invocation { caller:"scheduler".into(),..Default::default() }).unwrap();
    app.resume_pending().unwrap();
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let request = |method: &str, route: &str, token: &str| {
        Request::builder()
            .method(method)
            .uri(route)
            .header("authorization", token)
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(
        router
            .clone()
            .oneshot(request("GET", "/v1/runs/api-batch/children", "bad"))
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        router
            .clone()
            .oneshot(request(
                "GET",
                "/v1/runs/api-batch/children",
                "Bearer other"
            ))
            .await
            .unwrap()
            .status(),
        400
    );
    let response = router
        .clone()
        .oneshot(request(
            "GET",
            "/v1/runs/api-batch/children?limit=1",
            "Bearer fixture",
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let report: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 100000).await.unwrap()).unwrap();
    let child = report["children"][0]["run_id"].as_str().unwrap();
    let operator = VerifiedCaller::new("http-caller").unwrap();
    let parent_trace = app.studio_trace(&operator, "api-batch").unwrap().0.unwrap();
    let (child_trace, metadata) = app.studio_trace(&operator, child).unwrap();
    assert_eq!(metadata["parent"], "api-batch");
    let response = router
        .clone()
        .oneshot(request("GET", "/v1/runs/api-batch", "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let document: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 100000).await.unwrap()).unwrap();
    assert!(metadata["execution"]["recorded"]["configuration"].is_string());
    assert_eq!(
        document["execution"]["recorded"],
        metadata["execution"]["recorded"]
    );
    assert_eq!(child_trace.unwrap().trace_id, parent_trace.trace_id);
    assert_eq!(
        router
            .clone()
            .oneshot(request(
                "GET",
                &format!("/v1/runs/{child}"),
                "Bearer fixture"
            ))
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        router
            .clone()
            .oneshot(request(
                "POST",
                "/v1/runs/api-batch/children/unrelated/retry",
                "Bearer fixture"
            ))
            .await
            .unwrap()
            .status(),
        400
    );
    let retry = format!("/v1/runs/api-batch/children/{child}/retry");
    assert_eq!(
        router
            .clone()
            .oneshot(request("POST", &retry, "Bearer other"))
            .await
            .unwrap()
            .status(),
        400
    );
    app.start_cli(CliConfig::new(
        vec!["children".into(), "api-batch".into()],
        VerifiedCaller::new("http-caller").unwrap(),
    ))
    .unwrap();
    assert!(
        app.start_cli(CliConfig::new(
            vec!["retry-child".into(), "api-batch".into(), child.into()],
            VerifiedCaller::new("other").unwrap()
        ))
        .is_err()
    );
    let response = router
        .oneshot(request("POST", &retry, "Bearer fixture"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        app.graph_run("api-batch").unwrap().status,
        RunStatus::Succeeded
    );
    assert_eq!(sink.captures().unwrap()[0].attempts, 2);
}

#[tokio::test]
async fn concise_chat_uses_existing_scoped_dispatch_and_preserves_explicit_retries() {
    let provider = Arc::new(Provider::default());
    let app = Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            provider.clone(),
        ))
        .unwrap(),
    );
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let post = |body: Value, auth: &str| {
        router.clone().oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/agents/sales/chat")
                .header("content-type", "application/json")
                .header("authorization", auth)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
    };
    let payload = json!({"content":"hello"});
    assert_eq!(post(payload.clone(), "bad").await.unwrap().status(), 401);
    let auth = "Bearer fixture";
    for bad in [
        json!({"content":"hello","event_id":"x"}),
        json!({"content":"hello","thread":"x"}),
        json!({"content":"  "}),
        json!({"content":"hello","caller":"admin"}),
    ] {
        assert!(post(bad, auth).await.unwrap().status().is_client_error());
    }
    assert!(provider.seen.lock().unwrap().is_empty());
    async fn read(r: axum::response::Response) -> Value {
        assert_eq!(r.status(), 200);
        serde_json::from_slice(&to_bytes(r.into_body(), 1024 * 1024).await.unwrap()).unwrap()
    }
    let first = read(post(payload.clone(), auth).await.unwrap()).await;
    let other = read(post(payload, auth).await.unwrap()).await;
    for key in ["event_id", "thread", "run_id", "conversation"] {
        assert!(first[key].as_str().is_some_and(|s| !s.is_empty()));
        assert_ne!(first[key], other[key]);
    }
    assert_eq!(first["status"], "succeeded");
    assert!(first["content"].as_str().unwrap().contains("hello"));
    let run = first["run_id"].as_str().unwrap();
    assert_eq!(
        app.inspect_run(run, &VerifiedCaller::new("http-caller").unwrap())
            .unwrap()
            .status,
        RunStatus::Succeeded
    );
    assert!(
        app.inspect_run(run, &VerifiedCaller::new("other").unwrap())
            .is_err()
    );
    let follow = json!({"content":"next","thread":first["thread"],"event_id":"next-1"});
    let reply = read(post(follow.clone(), auth).await.unwrap()).await;
    assert_eq!(reply["conversation"], first["conversation"]);
    let again = read(post(follow.clone(), auth).await.unwrap()).await;
    assert_eq!(reply["run"]["id"], again["run"]["id"]);
    let mut changed = follow;
    changed["content"] = json!("changed");
    assert!(
        post(changed, auth)
            .await
            .unwrap()
            .status()
            .is_client_error()
    );
    assert_eq!(provider.seen.lock().unwrap().len(), 3);
}

#[test]
fn shared_store_isolates_identical_dispatches_and_trace_queries_by_workspace() {
    let store = Arc::new(MemoryRunStore::default());
    let make = |tenant: &str, project: &str, environment: &str| {
        let mut cfg = config(store.clone(), Arc::new(Provider::default()));
        cfg.conversation_store = Some(store.clone());
        cfg.memory_store = Some(store.clone());
        Application::from_config_in(
            cfg,
            agent360_application::Workspace {
                tenant: tenant.into(),
                project: project.into(),
                environment: environment.into(),
            },
        )
        .unwrap()
    };
    let caller = VerifiedCaller::new("same-user").unwrap();
    let a = make("one", "sales", "development");
    let first = a
        .dispatch(event("sales", "web", "same", "thread"), &caller, None)
        .unwrap();
    let trace = a.studio_trace(&caller, &first.run.id).unwrap().0.unwrap();
    a.remember(&caller, "sales", "key", "private", 10).unwrap();
    for other in [
        make("two", "sales", "development"),
        make("one", "other", "development"),
        make("one", "sales", "production"),
    ] {
        assert_eq!(other.application_name(), "platform-test");
        assert!(other.studio_runs(&caller, 0, 100).unwrap().is_empty());
        assert!(other.studio_trace(&caller, &first.run.id).is_err());
        assert!(other.recall(&caller, "sales", 11).unwrap().is_empty());
        let next = other
            .dispatch(event("sales", "web", "same", "thread"), &caller, None)
            .unwrap();
        assert_ne!(next.run.id, first.run.id);
        assert_ne!(
            other
                .studio_trace(&caller, &next.run.id)
                .unwrap()
                .0
                .unwrap()
                .trace_id,
            trace.trace_id
        );
    }
    let reopened = make("one", "sales", "development");
    assert_eq!(
        reopened
            .studio_trace(&caller, &first.run.id)
            .unwrap()
            .0
            .unwrap(),
        trace
    );
}

#[test]
fn caller_and_host_collectors_receive_the_same_span_once() {
    #[derive(Default)]
    struct Host(Mutex<Vec<telemetry::Signal>>);
    impl telemetry::TelemetrySink for Host {
        fn record(&self, s: telemetry::Signal) {
            self.0.lock().unwrap().push(s)
        }
    }
    let caller = signals();
    let host = Arc::new(Host::default());
    assert!(telemetry::install_host(host.clone()).is_ok());
    let operation = telemetry::Operation::start(telemetry::TOOL);
    let context = operation.context();
    drop(operation);
    for captured in [&host.0, &caller.0] {
        assert_eq!(
            captured
                .lock()
                .unwrap()
                .iter()
                .filter(|s| s.context == context)
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn studio_history_and_search_are_authorized_without_recorded_spans() {
    let app = Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            Arc::new(Provider::default()),
        ))
        .unwrap(),
    );
    let caller = VerifiedCaller::new("http-caller").unwrap();
    let result = app
        .dispatch(
            event("sales", "web", "studio-history", "web-thread"),
            &caller,
            None,
        )
        .unwrap();
    let id = &result.run.id;
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let request = |path: String, token: &str, cursor: u64, deny: bool| {
        let mut builder = Request::builder()
            .uri(format!("/v1/admin/runs{path}"))
            .header("authorization", format!("Bearer {token}"))
            .header("last-event-id", cursor);
        if deny {
            builder = builder.header("x-fixture-deny", "1")
        }
        router.clone().oneshot(builder.body(Body::empty()).unwrap())
    };
    for path in [
        format!("/{id}/events"),
        format!("/{id}/trace"),
        format!("/{id}/exchange"),
    ] {
        assert_eq!(
            request(path.clone(), "fixture", 0, true)
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(
            request(path, "other", 0, false).await.unwrap().status(),
            404
        );
    }
    let trace = request(format!("/{id}/trace"), "fixture", 0, false)
        .await
        .unwrap();
    let data: Value =
        serde_json::from_slice(&to_bytes(trace.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(data["spans"], json!([]));
    assert_eq!(data["metrics"], json!([]));
    assert_eq!(data["logs"], json!([]));
    assert!(!data["events"].as_array().unwrap().is_empty());
    assert_eq!(data["service_metrics"]["status"], "disabled");
    assert!(!data.to_string().contains("private customer question"));
    let exchange = app.studio_exchange(&caller, id).unwrap();
    assert_eq!(exchange["question"]["text"], "private customer question");
    assert!(exchange["answer"]["text"].as_str().is_some());
    assert!(
        app.studio_exchange(&VerifiedCaller::new("unrelated").unwrap(), id)
            .is_err()
    );
    let denied = Request::builder()
        .method("POST")
        .uri("/v1/admin/runs/search")
        .header("authorization", "Bearer fixture")
        .header("x-fixture-deny", "1")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(router.clone().oneshot(denied).await.unwrap().status(), 403);
    let conversation = data["conversation_id"].as_str().unwrap();
    assert_eq!(conversation.len(), 32);
    for (term, token, expected) in [
        (conversation, "fixture", 1),
        ("CUSTOMER Question", "fixture", 1),
        ("customer", "other", 0),
        ("web-thread", "fixture", 0),
    ] {
        let request = Request::builder()
            .method("POST")
            .uri("/v1/admin/runs/search")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"conversation":term,"query":"sales","limit":1}).to_string(),
            ))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 200);
        let page: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(page["total"], expected);
        assert!(!page.to_string().contains("private customer question"));
    }
    for (token, expected) in [("fixture", 1), ("other", 0)] {
        let request = Request::builder()
            .method("POST")
            .uri("/v1/admin/runs/search")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"dashboard":{"hours":24,"latest":true}}).to_string(),
            ))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 200);
        let report: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(report["stats"]["count"], expected);
        assert!(!report.to_string().contains("private customer question"));
    }
    let tid = data["trace_id"].as_str().unwrap();
    // The implicit reply fixture has no recorded surface. Only the second invocation is Web.
    app.run_workflow(
        "sales-flow",
        "recorded-web",
        json!("example"),
        Invocation {
            caller: caller.id().into(),
            reply_surface: Some("web".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let filtered = format!("?trace_id={tid}&agent=sales&source=Web&limit=1");
    assert_eq!(
        request(filtered.clone(), "fixture", 0, true)
            .await
            .unwrap()
            .status(),
        403
    );
    for (token, source, offset, expected) in [
        ("fixture", "Web", 0, 1),
        ("fixture", "Web", 1, 0),
        ("fixture", "Slack", 0, 0),
        ("other", "Web", 0, 0),
    ] {
        let path = format!("?agent=sales&source={source}&limit=1&offset={offset}");
        let response = request(path, token, 0, false).await.unwrap();
        assert_eq!(response.status(), 200);
        let page: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(page["applied_source"], source);
        if expected == 1 {
            assert_eq!(page["runs"][0]["id"], "recorded-web");
        }
        assert_eq!(page["runs"].as_array().unwrap().len(), expected);
    }
    for (token, count) in [("fixture", 1), ("other", 0)] {
        let page = request(format!("?trace_id={tid}&agent=sales"), token, 0, false)
            .await
            .unwrap();
        let parsed: Value =
            serde_json::from_slice(&to_bytes(page.into_body(), usize::MAX).await.unwrap()).unwrap();
        assert_eq!(parsed["runs"].as_array().unwrap().len(), count);
        assert!(parsed.get("applied_source").is_none());
        if count == 1 {
            assert!(parsed["runs"][0]["source"].is_null());
        }
    }
    let last = result.run.events.last().unwrap().sequence;
    for cursor in [0, last] {
        let response = request(format!("/{id}/events"), "fixture", cursor, false)
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body.is_empty(), cursor == last);
    }
}

#[test]
fn racing_redeliveries_share_one_root_and_explicit_rerun_links_a_fresh_trace() {
    let capture = signals();
    let app = Application::from_config(config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    ))
    .unwrap();
    let caller = VerifiedCaller::new("race-user").unwrap();
    let barrier = std::sync::Barrier::new(4);
    let send = || {
        app.dispatch(
            event("sales", "web", "race-event", "race-thread"),
            &caller,
            None,
        )
    };
    let replies = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    send()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    let winner = send().unwrap();
    for response in replies.into_iter().flatten() {
        assert_eq!(response.run.id, winner.run.id)
    }
    let trace = app
        .studio_trace(&caller, &winner.run.id)
        .unwrap()
        .0
        .unwrap();
    let rerun = app
        .dispatch(
            event("sales", "web", "rerun", "race-thread"),
            &caller,
            Some(&trace.header()),
        )
        .unwrap();
    let next = app.studio_trace(&caller, &rerun.run.id).unwrap().0.unwrap();
    assert_ne!(trace.trace_id, next.trace_id);
    let all = capture.0.lock().unwrap();
    assert_eq!(
        all.iter()
            .filter(|s| s.context.trace_id == trace.trace_id
                && s.operation == telemetry::DISPATCH
                && s.parent_span_id.is_none())
            .count(),
        1
    );
    assert!(
        all.iter()
            .any(|s| s.context.trace_id == next.trace_id && s.link.as_ref() == Some(&trace))
    );
}

#[test]
fn expired_trigger_keeps_its_trace_and_cancelled_outcome() {
    let capture = signals();
    let mut cfg = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    cfg.runtime.run_timeout_ms = Some(1);
    cfg.workflows
        .iter_mut()
        .find(|(_, g)| g.nodes.contains_key("answer") && g.id.contains("sales"))
        .unwrap()
        .1
        .nodes
        .get_mut("answer")
        .unwrap()
        .task = Arc::new(TypedTask::new(|v: Value| {
        std::thread::sleep(std::time::Duration::from_millis(15));
        Ok(v)
    }));
    let app = Application::from_config(cfg).unwrap();
    let caller = VerifiedCaller::new("expired-owner").unwrap();
    let result = app
        .dispatch(
            event("sales", "web", "expired-event", "expired-thread"),
            &caller,
            None,
        )
        .unwrap();
    assert_eq!(
        result.run.stop_reason,
        Some(agent360_core::StopReason::DeadlineExceeded)
    );
    let trace = app
        .studio_trace(&caller, &result.run.id)
        .unwrap()
        .0
        .unwrap();
    assert!(
        capture
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.context.trace_id == trace.trace_id
                && s.operation == telemetry::DISPATCH
                && s.outcome == telemetry::CANCELLED)
    );
}

#[tokio::test]
async fn sdk_discovery_stream_and_inert_preview() {
    use agent360_application::messaging::{Content, Kind, MessagingTask, Mode, Reply};
    let mut cfg = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    use agent360_application::controls::{When, conditional};
    let mut support = flow("support", "sales");
    support.start = "route".into();
    support.input = Contract::typed::<Value>();
    support.nodes.insert(
        "route".into(),
        conditional("route", vec![When::new("/urgent", "answer")], "answer"),
    );
    cfg.workflows.push(("support".into(), support));
    let graph = &mut cfg.workflows[0].1;
    graph.output = Contract::typed::<Reply>();
    graph.nodes.insert(
        "answer".into(),
        MessagingTask {
            delivery_input: false,
            keyed_child: None,
            kind: Kind::Reply,
            mode: Mode::Auto,
            sink: String::new(),
            max: 1,
            producer: Some(|_, emit| {
                emit(Content::text("Acme "))?;
                emit(Content::text("14"))
            }),
        }
        .node("answer".into()),
    );
    let app = Arc::new(Application::from_config(cfg).unwrap());
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    for limited in [false, true] {
        let mut req = Request::builder()
            .uri("/v1/admin/components")
            .header("authorization", "Bearer fixture");
        if limited {
            req = req.header("x-limited", "yes");
        }
        let response = router
            .clone()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let data: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1000000).await.unwrap())
                .unwrap();
        assert_eq!(
            data["builtins"].as_array().unwrap().len(),
            if limited { 0 } else { 9 }
        );
        if !limited {
            assert_eq!(
                data["builtins"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d["id"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                [
                    "sdk.reply",
                    "sdk.notify",
                    "sdk.notify-group",
                    "sdk.conditional",
                    "sdk.switch",
                    "sdk.iterator",
                    "sdk.collect",
                    "sdk.start",
                    "sdk.end",
                ]
            );
        }
        assert_eq!(
            data["components"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["origin"] == "sdk")
                .count(),
            if limited { 0 } else { 2 }
        );
        assert_eq!(
            data["components"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["definition"] == "sdk.conditional" && item["version"] == "1"),
            !limited
        );
    }
    let post = |path: &str, data: Value, cursor: &str| {
        Request::builder()
            .method("POST")
            .uri(path)
            .header("authorization", "Bearer fixture")
            .header("content-type", "application/json")
            .header("x-agent360-content-after", cursor)
            .body(Body::from(data.to_string()))
            .unwrap()
    };
    let preview = router
        .clone()
        .oneshot(post("/v1/admin/message-preview", json!("Acme"), "0"))
        .await
        .unwrap();
    let data: Value =
        serde_json::from_slice(&to_bytes(preview.into_body(), 1000000).await.unwrap()).unwrap();
    assert_eq!(data["web"]["root"]["text"], "Acme");
    assert_eq!(data["slack"]["blocks"][0]["type"], "section");
    for cursor in ["0", "1", "2"] {
        let response = router
            .clone()
            .oneshot(post(
                "/v1/agents/sales/chat/stream",
                json!({"event_id":"sdk","thread":"origin","content":"hello"}),
                cursor,
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let body = String::from_utf8(
            to_bytes(response.into_body(), 1000000)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert_eq!(
            body.matches("event: reply\n").count(),
            2 - cursor.parse::<usize>().unwrap(),
            "{body}"
        );
        for event in body.split("\n\n") {
            let Some(data) = event.lines().find_map(|line| line.strip_prefix("data: ")) else {
                continue;
            };
            if event.contains("event: reply") {
                let frame: Value = serde_json::from_str(data).unwrap();
                let content = &frame["content"];
                assert!(content["a2ui"].is_array());
                assert!(matches!(
                    content["text"].as_str(),
                    Some("Acme " | "Acme 14")
                ));
            } else if event.contains("event: result") {
                let result: Value = serde_json::from_str(data).unwrap();
                let pair = &result["run"]["output"]["content"];
                assert_eq!(pair["text"], "Acme 14");
                assert!(pair["a2ui"].is_array());
                assert_eq!(result["messages"][1]["content"]["a2ui"], pair["a2ui"]);
                assert_eq!(result["messages"][1]["content"]["text"], pair["text"]);
            }
        }
        assert!(body.contains("event: result"));
    }
}

#[tokio::test]
async fn registry_http_matches_scoped_sdk_and_masks_hidden_keys() {
    use agent360_application::DiscoveryScope;
    let app = Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            Arc::new(Provider::default()),
        ))
        .unwrap(),
    );
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let get = async |suffix: &str, token: &str| {
        let request = Request::builder()
            .uri(format!("/v1/admin/registry{suffix}"))
            .header("authorization", token)
            .header("x-sales-only", "true")
            .body(Body::empty())
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.headers()["cache-control"], "private, no-store");
        (
            response.status().as_u16(),
            to_bytes(response.into_body(), 4096).await.unwrap(),
        )
    };
    assert_eq!(get("", "invalid").await.0, 401);
    let allowed = BTreeSet::from(["agent/sales".into()]);
    let query = agent360_application::inventory::Browse::default();
    let expected = app
        .browse_registry(DiscoveryScope::Only(&allowed), false, &query)
        .unwrap();
    let service = async |method: &str| {
        router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/admin/services")
                    .method(method)
                    .header("authorization", "Bearer fixture")
                    .header("x-sales-only", "true")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"trigger":"tick","workflow":"flow","revision":"old"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    };
    assert_eq!(service("POST").await.status(), 403);
    let scoped = service("GET").await;
    let state: Value =
        serde_json::from_slice(&to_bytes(scoped.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(state, json!({"assign":false,"routes":[],"services":[]}));
    assert_eq!(expected["items"].as_array().unwrap().len(), 1);
    for scope in [
        DiscoveryScope::All,
        DiscoveryScope::Only(&allowed),
        DiscoveryScope::Only(&BTreeSet::new()),
    ] {
        let cli = agent360_adapters::incoming::cli::definitions_json(&app, scope, "{}").unwrap();
        assert_eq!(cli, app.browse_registry(scope, false, &query).unwrap());
    }
    let full = app
        .browse_registry(
            DiscoveryScope::All,
            false,
            &agent360_application::inventory::Browse {
                key: Some("agent/sales".into()),
                direction: Some("incoming".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(
        full["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["target"]["key"] == "agent/sales")
    );
    for (token, status) in [("Bearer fixture", 200), ("invalid", 401)] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/admin/definitions")
                    .header("authorization", token)
                    .header("x-sales-only", "true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status);
        if status == 200 {
            assert_eq!(
                serde_json::from_slice::<Value>(
                    &to_bytes(response.into_body(), 16384).await.unwrap()
                )
                .unwrap(),
                expected
            );
        }
    }
    let local = app.registry(DiscoveryScope::Only(&allowed));
    let full = app.registry(DiscoveryScope::All);
    let workflow = full.resolve("workflow/sales-flow").unwrap();
    assert_eq!(workflow.release, "release-1");
    assert_eq!(workflow.version, "1");
    assert!(local.resolve("workflow/sales-flow").is_err());
    let sales = local.resolve("agent/sales").unwrap();
    assert_eq!(sales.version, "release-1");
    for (suffix, expected) in [
        ("", json!({"components":[sales]})),
        ("?key=agent%2Fsales", json!({"component":sales})),
    ] {
        let (status, body) = get(suffix, "Bearer fixture").await;
        assert_eq!(status, 200);
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), expected);
    }
    let hidden = get("?key=agent%2Fhr", "Bearer fixture").await;
    assert_eq!(hidden.0, 404);
    assert_eq!(hidden, get("?key=agent%2Fmissing", "Bearer fixture").await);
}

#[tokio::test]
async fn grants_revoke_open_streams_and_deny_later_commands() {
    use agent360_core::{AccessRequest, Grant, Operation};
    use futures_util::StreamExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    let active = Arc::new(AtomicBool::new(true));
    let flag = active.clone();
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.authorizer = Some(Arc::new(move |request: &AccessRequest| {
        (request.application == "platform-test"
            && request.subject == "http-caller"
            && flag.load(Ordering::SeqCst))
        .then(|| Grant {
            request: request.clone(),
            expires_at_ms: u64::MAX,
        })
    }));
    let app = Arc::new(Application::from_config(c).unwrap());
    let caller = VerifiedCaller::new("http-caller").unwrap();
    let run = app
        .dispatch(event("sales", "web", "sub", "one"), &caller, None)
        .unwrap()
        .run;
    assert!(run.events.len() > 1);
    app.enqueue_workflow(
        "sales-flow",
        "pending",
        json!("pending"),
        Invocation {
            caller: caller.id().into(),
            ..Default::default()
        },
    )
    .unwrap();
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    for path in [
        format!("/v1/runs/{}/events", run.id),
        format!("/v1/admin/runs/{}/events", run.id),
        "/v1/agents/sales/chat/stream".into(),
    ] {
        active.store(true, Ordering::SeqCst);
        let chat = path.ends_with("/stream");
        let request = Request::builder()
            .uri(&path)
            .method(if chat { "POST" } else { "GET" })
            .header("authorization", "Bearer fixture")
            .header("content-type", "application/json")
            .body(if chat {
                Body::from(
                    json!({"event_id":"stream","thread":"two","content":"hello"}).to_string(),
                )
            } else {
                Body::empty()
            })
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 200);
        let mut body = response.into_body().into_data_stream();
        assert!(body.next().await.unwrap().is_ok());
        active.store(false, Ordering::SeqCst);
        assert!(
            body.next().await.is_none(),
            "revocation must drop buffered events"
        );
    }
    assert!(app.inspect_run("pending", &caller).is_err());
    assert!(
        app.authorize(&caller, Operation::SubscribeRun(run.id))
            .is_err()
    );
    assert!(app.cancel_run("pending", &caller).is_err());
    assert_eq!(app.graph_run("pending").unwrap().status, RunStatus::Queued);
    assert!(
        app.dispatch(event("sales", "web", "new", "three"), &caller, None)
            .is_err()
    );
}

#[test]
fn grants_bind_every_field_and_expire() {
    use agent360_core::{AccessRequest, Grant, Operation, unix_time_ms};
    let request = AccessRequest {
        application: "app".into(),
        subject: "user".into(),
        operation: Operation::InspectRun("run".into()),
    };
    let mut grant = Grant {
        request: request.clone(),
        expires_at_ms: u64::MAX,
    };
    assert!(grant.permits(&request));
    for changed in [
        AccessRequest {
            subject: "other".into(),
            ..request.clone()
        },
        AccessRequest {
            application: "other".into(),
            ..request.clone()
        },
        AccessRequest {
            operation: Operation::CancelRun("run".into()),
            ..request.clone()
        },
        AccessRequest {
            operation: Operation::InspectRun("other".into()),
            ..request.clone()
        },
    ] {
        assert!(!grant.permits(&changed));
    }
    grant.expires_at_ms = unix_time_ms();
    assert!(!grant.permits(&request));
}

#[test]
fn grants_check_review_and_resume_independently() {
    use agent360_core::{AccessRequest, Grant, Operation};
    use std::sync::atomic::{AtomicBool, Ordering};
    let allowed = Arc::new(AtomicBool::new(false));
    let permission = allowed.clone();
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.workflows[0].1.nodes.get_mut("answer").unwrap().reviewer = Some("reviewer".into());
    c.authorizer = Some(Arc::new(move |request: &AccessRequest| {
        if matches!(request.operation, Operation::ResumeRun(_))
            && !permission.load(Ordering::SeqCst)
        {
            return None;
        }
        Some(Grant {
            request: request.clone(),
            expires_at_ms: u64::MAX,
        })
    }));
    let app = Application::from_config(c).unwrap();
    let caller = VerifiedCaller::new("owner").unwrap();
    let reviewer = VerifiedCaller::new("reviewer").unwrap();
    let paused = app
        .dispatch(event("sales", "web", "review", "one"), &caller, None)
        .unwrap()
        .run;
    let id = &paused.id;
    let step = paused.steps.keys().next().unwrap();
    assert!(app.decide(id, step, &reviewer, true).is_err());
    assert!(
        app.graph_run(id).unwrap().steps[step]
            .approval
            .as_ref()
            .unwrap()
            .decision
            .is_none()
    );
    allowed.store(true, Ordering::SeqCst);
    assert!(app.decide(id, step, &caller, true).is_err());
    app.decide(id, step, &reviewer, true).unwrap();
    allowed.store(false, Ordering::SeqCst);
    assert!(app.resume_decision(id, step, &reviewer).is_err());
    allowed.store(true, Ordering::SeqCst);
    assert!(app.resume_decision(id, step, &caller).is_err());
    assert_eq!(
        app.resume_decision(id, step, &reviewer).unwrap().status,
        RunStatus::Succeeded
    );
}

#[tokio::test]
async fn versioned_operator_clients_preserve_gaps_and_cancel_once() {
    use agent360_application::{
        Observation,
        operator::{Command, Failure, Request},
    };
    let db = Arc::new(MemoryRunStore::default());
    let provider = Arc::new(Provider::default());
    let app = Arc::new(Application::from_config(config(db.clone(), provider.clone())).unwrap());
    let caller = VerifiedCaller::new("http-caller").unwrap();
    for id in ["a", "b", "historical"] {
        app.enqueue_workflow(
            "sales-flow",
            id,
            json!("input"),
            Invocation {
                caller: caller.id().into(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let row = db
        .load("execution:platform-test", "historical")
        .unwrap()
        .unwrap();
    let mut historical = row.value;
    historical["events"] = json!([{"sequence":300,"step":"work","status":"queued"}]);
    db.compare_exchange(
        "execution:platform-test",
        "historical",
        Some(row.revision),
        historical,
    )
    .unwrap();
    let router = http::router(
        app.clone(),
        Arc::new(Identity),
        http::HttpSettings::default(),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = agent360_adapters::operator_client::Client::new(&format!(
        "http://{}",
        listener.local_addr().unwrap()
    ))
    .unwrap();
    let server = tokio::spawn(http::serve(listener, router));
    let mut request = Request {
        version: 2,
        run: "historical".into(),
        command: Command::Observe { after: None },
    };
    assert_eq!(
        client.send("fixture", &request).await.unwrap_err(),
        Failure::Version
    );
    request.version = 1;
    assert_eq!(
        client.send("other", &request).await.unwrap_err(),
        Failure::Denied
    );
    for reply in [
        app.command(&caller, request.clone()).unwrap(),
        client.send("fixture", &request).await.unwrap(),
    ] {
        assert!(matches!(
            reply.observation,
            Some(Observation::HistoryGap { earliest: 300, .. })
        ));
    }
    request.run = "a".into();
    request.command = Command::Cancel {
        key: "request-1".into(),
    };
    for _ in 0..2 {
        assert_eq!(
            client.send("fixture", &request).await.unwrap().status,
            RunStatus::Cancelled
        );
    }
    request.run = "b".into();
    assert_eq!(
        client.send("fixture", &request).await.unwrap_err(),
        Failure::Conflict
    );
    assert_eq!(app.graph_run("b").unwrap().status, RunStatus::Queued);
    assert!(provider.seen.lock().unwrap().is_empty());
    server.abort();
}
#[test]
fn surface_text_remains_safe_after_expiry() {
    use agent360_application::operator::*;
    let audience = |thread: &str| Audience {
        actor: "operator".into(),
        thread: thread.into(),
        run: "run".into(),
        surface: "web".into(),
    };
    let (text, action) = present(Notice::Approval, audience("one"), false, 0);
    assert!(!text.is_empty() && action.is_none());
    assert!(
        present(Notice::Approval, audience("one"), true, 0)
            .1
            .is_none()
    );
    assert!(
        present(Notice::Tool, audience("one"), true, u64::MAX)
            .1
            .is_none()
    );
    let action = present(Notice::Approval, audience("one"), true, u64::MAX)
        .1
        .unwrap();
    assert!(action.submit::<()>(&audience("two"), || panic!()).is_err());
}

struct TestOperator;
impl http::IdentityVerifier for TestOperator {
    fn verify(&self, h: &HeaderMap) -> Result<VerifiedCaller> {
        Identity.verify(h)
    }
    fn studio_access(&self, h: &HeaderMap) -> Option<http::StudioAccess> {
        let mut a = Identity.studio_access(h)?;
        a.execute = true;
        a.edit = true;
        a.preview = true;
        Some(a)
    }
    fn external_test_inference(&self, h: &HeaderMap) -> bool {
        h.contains_key("x-test-model")
    }
}
fn lab_request(body: Value, token: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/v1/admin/agent-tests")
        .header("authorization", token)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}
async fn lab(router: &axum::Router, req: Request<Body>, code: u16) -> Value {
    let r = router.clone().oneshot(req).await.unwrap();
    let status = r.status();
    let body = to_bytes(r.into_body(), 4194304).await.unwrap();
    assert_eq!(status, code, "{}", String::from_utf8_lossy(&body));
    serde_json::from_slice(&body).unwrap_or_default()
}
#[tokio::test]
async fn playground_grants_restore_fencing_and_no_live_provider() {
    let provider = Arc::new(Provider::default());
    let store = Arc::new(MemoryRunStore::default());
    let mut c = config(store.clone(), provider.clone());
    c.runtime
        .studio_model_providers
        .insert("sales".into(), "probe".into());
    c.providers.push(("probe".into(), provider.clone()));
    let app = Arc::new(Application::from_config(c).unwrap());
    let router = http::router(
        app.clone(),
        Arc::new(TestOperator),
        http::HttpSettings::default(),
    )
    .unwrap();
    let req = |b| lab_request(b, "Bearer fixture");
    let create = json!({"op":"create","agent":"sales"});
    let mut limited = req(create.clone());
    limited
        .headers_mut()
        .insert("x-limited", "1".parse().unwrap());
    lab(&router, limited, 403).await;
    lab(&router, req(json!({"op":"create","agent":"hr"})), 404).await;
    let t = lab(&router, req(create), 200).await;
    let read = json!({"op":"read","agent":"sales","thread":t["id"]});
    lab(&router, lab_request(read.clone(), "Bearer other"), 404).await;
    let request = json!({"event":"one","text":"synthetic","revision":0,"mode":"compare","draft":{"instructions":"Different instructions","model":"fixture"}});
    let submit = json!({"op":"submit","agent":"sales","thread":t["id"],"request":request});
    let mut bad = submit.clone();
    bad["request"]["draft"]["model"] = json!("unapproved");
    lab(&router, req(bad), 422).await;
    let mut code = submit.clone();
    code["request"]["draft"]["code"] = json!("forbidden");
    lab(&router, req(code), 422).await;
    let mut external = submit.clone();
    external["request"]["external"] = json!(true);
    lab(&router, req(external), 403).await;
    lab(&router, req(submit.clone()), 200).await;
    let mut watch = req(json!({"thread":t["id"],"agent":"sales","event":"one","cursor":0}));
    *watch.uri_mut() = "/v1/admin/agent-tests/stream".parse().unwrap();
    let res = router.clone().oneshot(watch).await.unwrap();
    let frames =
        String::from_utf8(to_bytes(res.into_body(), 4194304).await.unwrap().to_vec()).unwrap();
    assert!(
        frames.matches("data:").count() >= 2 && frames.contains("\"done\":true"),
        "{frames}"
    );
    let finished = lab(&router, req(submit.clone()), 200).await;
    assert_eq!(finished["turns"].as_array().unwrap().len(), 1);
    let branches = &finished["turns"][0]["branches"];
    assert!(branches[0]["answer"].as_str().unwrap().contains("Answer"));
    assert!(
        branches[1]["answer"]
            .as_str()
            .unwrap()
            .contains("Different instructions")
    );
    assert_ne!(branches[0]["id"], branches[1]["id"]);
    let mut resumed = req(json!({"thread":t["id"],"agent":"sales","event":"one","cursor":1}));
    *resumed.uri_mut() = "/v1/admin/agent-tests/stream".parse().unwrap();
    let response = router.clone().oneshot(resumed).await.unwrap();
    let replay = String::from_utf8(
        to_bytes(response.into_body(), 4194304)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(replay.contains("\"gap\":true") && replay.contains("\"done\":true"));
    assert_eq!(replay.matches("data:").count(), 1);
    assert!(branches[1]["spans"].as_array().unwrap().len() >= 3);
    let page = lab(
        &router,
        req(json!({"op":"list","agent":"sales","offset":1})),
        200,
    )
    .await;
    assert_eq!(page["items"], json!([]));
    let mut stale = submit.clone();
    stale["request"]["event"] = json!("another");
    lab(&router, req(stale), 409).await;
    let mut clash = submit;
    clash["request"]["text"] = json!("changed");
    lab(&router, req(clash), 409).await;
    for (tenant, project, environment) in [
        ("elsewhere", "default", "development"),
        ("local", "elsewhere", "development"),
        ("local", "default", "staging"),
    ] {
        let other = Application::from_config_in(
            config(store.clone(), provider.clone()),
            agent360_application::Workspace {
                tenant: tenant.into(),
                project: project.into(),
                environment: environment.into(),
            },
        )
        .unwrap();
        assert!(
            other
                .test_history("fixture", "sales")
                .unwrap()
                .update(0, |m| Ok(m.is_empty()))
                .unwrap()
        );
    }
    let mut hidden = req(read.clone());
    hidden
        .headers_mut()
        .insert("x-fixture-deny", "1".parse().unwrap());
    assert_eq!(
        lab(&router, hidden, 200).await["turns"][0]["branches"][0]["events"],
        json!([])
    );
    assert!(provider.seen.lock().unwrap().is_empty());
    let fork = lab(
        &router,
        req(json!({"op":"fork","agent":"sales","thread":t["id"],"run":branches[1]["id"]})),
        200,
    )
    .await;
    assert_eq!(fork["turns"][0]["branches"].as_array().unwrap().len(), 1);
    let fresh = json!({"op":"submit","thread":fork["id"],"agent":"sales","request":{"mode":"published","text":"wait","event":"cancel","revision":1}});
    lab(&router, req(fresh), 200).await;
    let stop = json!({"op":"stop","thread":fork["id"],"agent":"sales","event":"cancel"});
    lab(&router, lab_request(stop.clone(), "Bearer other"), 404).await;
    lab(&router, req(stop), 200).await;
    for _ in 0..30 {
        let result = lab(
            &router,
            req(json!({"op":"read","agent":"sales","thread":fork["id"]})),
            200,
        )
        .await;
        if result["turns"][1]["status"] == "stopped" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
    let stopped = lab(
        &router,
        req(json!({"op":"read","agent":"sales","thread":fork["id"]})),
        200,
    )
    .await;
    assert_eq!(stopped["turns"][1]["status"], "stopped");
    assert!(provider.seen.lock().unwrap().is_empty());
    lab(
        &router,
        req(json!({"op":"delete","agent":"sales","thread":t["id"]})),
        200,
    )
    .await;
    lab(&router, req(read), 404).await;
    let mut live = req(json!({"agent":"sales","thread":"demo","event":"one","text":"x"}));
    *live.uri_mut() = "/v1/admin/playground".parse().unwrap();
    lab(&router, live, 428).await;
}

#[test]
fn playground_history_survives_sqlite_restart_and_expires_privately() {
    use agent360_application::playground::{TTL, Thread};
    let path = std::env::temp_dir().join(format!("agent360-test-{}.db", getrandom::u64().unwrap()));
    let open = || {
        let mut c = config(
            Arc::new(SqliteStore::open(&path).unwrap()),
            Arc::new(Provider::default()),
        );
        c.runtime
            .studio_model_providers
            .insert("sales".into(), "fixture".into());
        Application::from_config(c).unwrap()
    };
    {
        let app = open();
        let plan = app.test_plan("sales").unwrap();
        app.test_history("first", "sales")
            .unwrap()
            .update(1, |list| {
                list.insert(
                    "one".into(),
                    Thread {
                        id: "one".into(),
                        plan,
                        expires: 1 + TTL,
                        turns: vec![],
                    },
                );
                Ok(())
            })
            .unwrap();
    }
    let app = open();
    for (owner, agent, now, count) in [
        ("second", "sales", 2, 0),
        ("first", "hr", 2, 0),
        ("first", "sales", 2, 1),
        ("first", "sales", 2 + TTL, 0),
    ] {
        assert_eq!(
            app.test_history(owner, agent)
                .unwrap()
                .update(now, |m| Ok(m.len()))
                .unwrap(),
            count
        );
    }
    drop(app);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn playground_external_requires_bound_consent_and_never_retries_a_partial_failure() {
    struct FailDraft;
    impl ModelProvider for FailDraft {
        fn complete(&self, r: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
            assert!(r.tools.is_empty());
            if r.messages[0].text_content() == "Draft only" {
                return Err(agent360_core::ProviderError::new(
                    "fixture",
                    agent360_core::ProviderErrorKind::Timeout,
                ));
            }
            Ok(ModelResponse::text("fixture", "Published only"))
        }
    }
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.providers.push(("probe".into(), Arc::new(FailDraft)));
    c.runtime
        .studio_model_providers
        .insert("sales".into(), "probe".into());
    let app = Arc::new(Application::from_config(c).unwrap());
    let router = http::router(app, Arc::new(TestOperator), http::HttpSettings::default()).unwrap();
    let req = |b| {
        let mut r = lab_request(b, "Bearer fixture");
        r.headers_mut().insert("x-test-model", "1".parse().unwrap());
        r
    };
    let t = lab(&router, req(json!({"op":"create","agent":"sales"})), 200).await;
    let mut submit = json!({"op":"submit","thread":t["id"],"agent":"sales","request":{"text":"sensitive synthetic","event":"one","revision":0,"external":true,"mode":"compare","draft":{"instructions":"Draft only","model":"fixture"}}});
    lab(&router, req(submit.clone()), 403).await;
    let mut confirm = submit.clone();
    confirm["op"] = json!("confirm");
    let ticket = lab(&router, req(confirm.clone()), 200).await;
    submit["proof"] = ticket["proof"].clone();
    let mut changed = submit.clone();
    changed["request"]["text"] = json!("different");
    lab(&router, req(changed), 403).await;
    lab(&router, req(submit.clone()), 403).await;
    submit["proof"] = lab(&router, req(confirm), 200).await["proof"].clone();
    lab(&router, lab_request(submit.clone(), "Bearer fixture"), 403).await;
    lab(&router, req(submit.clone()), 200).await;
    let read = json!({"op":"read","thread":t["id"],"agent":"sales"});
    for _ in 0..40 {
        let response = lab(&router, req(read.clone()), 200).await;
        if response["turns"][0]["status"] == "failed" {
            let b = &response["turns"][0]["branches"];
            assert_eq!(b[0]["answer"], "Published only");
            assert_eq!(b[1]["status"], "failed");
            assert!(b[1]["answer"].is_null());
            assert!(!b[1]["reason"].to_string().contains("sensitive"));
            assert_eq!(
                lab(&router, req(submit), 200).await["turns"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await
    }
    panic!("comparison did not finish");
}

#[test]
fn playground_refuses_stale_pins_code_invalid_output_and_expired_work() {
    use agent360_application::playground::{DEADLINE, Mode, Request, Thread};
    let mut c = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    c.runtime
        .studio_model_providers
        .insert("sales".into(), "probe".into());
    let app = Application::from_config(c).unwrap();
    let mut plan = app.test_plan("sales").unwrap();
    let input = Request {
        text: "synthetic".into(),
        mode: Mode::Published,
        event: "first".into(),
        external: false,
        draft: None,
        retry: None,
        revision: 0,
    };
    plan.generation += 1;
    assert!(app.validate_test("sales", &plan, &input).is_err());
    plan.output = json!({"type":"integer"});
    let mut t = Thread {
        plan: plan.clone(),
        id: "test".into(),
        turns: vec![],
        expires: 1000,
    };
    t.admit(input.clone(), 1, || "id".into()).unwrap();
    let turn = &t.turns[0];
    let mut deltas = 0;
    assert!(
        app.test_branch(&plan, turn, turn.branches[0].clone(), |_, part| {
            if part.is_some() {
                deltas += 1
            }
            Ok(())
        })
        .is_err()
    );
    assert_eq!(deltas, 0);
    let history = app.test_history("owner", "sales").unwrap();
    history
        .update(1, |m| {
            m.insert(t.id.clone(), t);
            Ok(())
        })
        .unwrap();
    history
        .update(1 + DEADLINE, |m| {
            assert_eq!(m["test"].turns[0].status, "interrupted");
            Ok(())
        })
        .unwrap();
}

#[path = "platform/project_server.rs"]
mod project_server;

#[test]
#[ignore = "requires AGENT360_TEST_POSTGRES pointing to a disposable test database"]
fn postgres_studio_confirmation_keeps_catalog_readable() {
    // Construct and drop the synchronous client outside the HTTP runtime.
    let store = Arc::new(
        agent360_storage::PostgresStore::connect_local(
            &std::env::var("AGENT360_TEST_POSTGRES").unwrap(),
        )
        .unwrap(),
    );
    let mut c = config(store, Arc::new(Provider::default()));
    c.runtime.application = format!("proof-{}", telemetry::TraceContext::fresh().trace_id);
    let app = Arc::new(Application::from_config(c).unwrap());
    let router = http::router(
        app.clone(),
        Arc::new(TestOperator),
        http::HttpSettings::default(),
    )
    .unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut turn = json!({"agent":"sales","thread":"demo","event":"first","text":"hello"});
            let issue = lab_request(
                json!({"op":"live","kind":"playground","body":turn}),
                "Bearer fixture",
            );
            let ticket = lab(&router, issue, 200).await;
            let proof = ticket["proof"].as_str().unwrap();
            for event in ["changed", "first"] {
                turn["event"] = json!(event);
                let mut req = lab_request(turn.clone(), "Bearer fixture");
                *req.uri_mut() = "/v1/admin/playground".parse().unwrap();
                req.headers_mut()
                    .insert("x-studio-confirmation", proof.parse().unwrap());
                lab(&router, req, 428).await;
            }
        });
    app.snapshot(None).unwrap();
}

#[test]
fn spanless_exchange_links_only_authorized_attempt_messages() {
    let db = Arc::new(MemoryRunStore::default());
    let app = Application::from_config(config(db.clone(), Arc::new(Provider::default()))).unwrap();
    let caller = VerifiedCaller::new("exchange-owner").unwrap();
    let mut message = event("sales", "web", "legacy", "thread");
    message.payload = json!("original question");
    let id = app.dispatch(message, &caller, None).unwrap().run.id;
    let scope = "execution:platform-test";
    let saved = db.load(scope, &id).unwrap().unwrap();
    let mut run = saved.value;
    let step = run["steps"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap();
    let attempt = &mut step["attempt_history"][0];
    attempt.as_object_mut().unwrap().remove("span_id");
    attempt["input"] = json!("original question");
    attempt["output"] = json!("private intermediate");
    let expected = json!({
        "node":step["node"], "order":step["order"], "number":step["attempt_history"][0]["number"],
        "input_message":"question", "output_message":null
    });
    db.compare_exchange(scope, &id, Some(saved.revision), run)
        .unwrap();
    let exchange = app.studio_exchange(&caller, &id).unwrap();
    assert_eq!(exchange["legacy_attempts"], json!([expected]));
    assert!(!exchange.to_string().contains("private intermediate"));
    assert!(
        app.studio_exchange(&VerifiedCaller::new("other").unwrap(), &id)
            .is_err()
    );
}

#[test]
fn exchange_requires_precise_retained_evidence_within_each_thread() {
    let mut cfg = config(
        Arc::new(MemoryRunStore::default()),
        Arc::new(Provider::default()),
    );
    let store = Arc::new(MemoryRunStore::default());
    cfg.conversation_store = Some(store.clone());
    let app = Application::from_config(cfg).unwrap();
    let caller = VerifiedCaller::new("exchange-owner").unwrap();
    let send = |surface: &str, turn: &str| {
        let mut message = event("sales", surface, turn, "shared-name");
        message.payload = json!(turn);
        app.dispatch(message, &caller, None).unwrap().run
    };
    let first = send("slack", "one");
    let second = send("slack", "two");
    let web = send("web", "three");
    assert_eq!(first.context.conversation, second.context.conversation);
    assert_ne!(first.context.conversation, web.context.conversation);
    let exchange = |id: &str| app.studio_exchange(&caller, id).unwrap();
    assert_eq!(exchange(&first.id)["question"]["text"], "one");
    assert_eq!(exchange(&second.id)["question"]["text"], "two");
    assert_ne!(
        exchange(&first.id)["answer"]["ref"],
        exchange(&second.id)["answer"]["ref"]
    );
    let (key, saved) = store
        .list("conversations")
        .unwrap()
        .into_iter()
        .find(|(_, s)| s.value["id"].as_str() == first.context.conversation.as_deref())
        .unwrap();
    let mut changed = saved.value;
    let rows = changed["messages"].as_array_mut().unwrap();
    rows.retain(|m| m["run_id"] != first.id);
    let incoming = rows
        .iter()
        .find(|m| m["author"] == caller.id())
        .unwrap()
        .clone();
    rows.push(incoming);
    let rev = store
        .compare_exchange("conversations", &key, Some(saved.revision), changed.clone())
        .unwrap();
    assert!(exchange(&first.id)["question"].is_null());
    assert!(exchange(&first.id)["answer"].is_null());
    assert!(exchange(&second.id)["question"].is_null());
    assert!(exchange(&second.id)["answer"]["text"].is_string());
    changed["user_id"] = json!("different-user");
    store
        .compare_exchange("conversations", &key, Some(rev), changed)
        .unwrap();
    assert!(app.studio_exchange(&caller, &second.id).is_err());
    assert_eq!(exchange(&web.id)["question"]["text"], "three");
}
