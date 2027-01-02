use agent360_application::{
    Agent, AgentPolicy, AgentRegistration, Application, ApplicationConfig, ChatSurface, Contract,
    Effect, Graph, IncomingEvent, Input, Invocation, Node, NotificationRoute, Transition, Trigger,
    TriggeredWorkflow, VerifiedCaller, tasks::CallTask,
};
use agent360_core::{
    ComponentCall, DeliveryInput, DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink,
    FanOutInput, FanOutOptions, Message, ModelProvider, ModelRequest, ModelResponse,
    ResolvedNotification, Result, RunStatus, RunStore, StateStore,
};
use agent360_storage::{MemoryRunStore, SqliteStore};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct Provider(Mutex<Vec<Vec<Message>>>);
impl ModelProvider for Provider {
    fn complete(&self, request: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        self.0.lock().unwrap().push(request.messages.clone());
        Ok(ModelResponse::text(
            "fixture",
            "Notification follow-up acknowledged.",
        ))
    }
}
#[derive(Default)]
struct Transport(Mutex<BTreeMap<String, (DeliveryRequest, DeliveryReceipt)>>);
impl DeliverySink for Transport {
    fn recorded(&self, request: &DeliveryRequest) -> Result<Option<DeliveryOutcome>> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(&request.idempotency_key)
            .map(|(_, receipt)| DeliveryOutcome::Delivered {
                receipt: receipt.clone(),
            }))
    }
    fn send(&self, request: &DeliveryRequest, _: &Invocation) -> Result<DeliveryOutcome> {
        let mut sends = self.0.lock().unwrap();
        if let Some((old, receipt)) = sends.get(&request.idempotency_key) {
            assert_eq!(old, request);
            return Ok(DeliveryOutcome::Delivered {
                receipt: receipt.clone(),
            });
        }
        let target: ResolvedNotification = serde_json::from_value(request.content.clone()).unwrap();
        let thread = target.thread_ref.clone().unwrap_or_else(|| {
            json!([
                "TTEST",
                format!("D{}", target.external_user),
                format!("{}.0", sends.len() + 10)
            ])
            .to_string()
        });
        let receipt = DeliveryReceipt {
            id: format!("receipt-{}", sends.len()),
            metadata: json!({"thread_ref":thread,"conversation_id":target.conversation_id}),
        };
        sends.insert(
            request.idempotency_key.clone(),
            (request.clone(), receipt.clone()),
        );
        Ok(DeliveryOutcome::Delivered { receipt })
    }
}
fn node(id: &str, call: ComponentCall, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(CallTask(call)),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Idempotent,
        reviewer: None,
    }
}
fn graph(id: &str, nodes: Vec<Node>, input: Contract) -> Graph {
    Graph {
        id: id.into(),
        version: "1".into(),
        start: nodes[0].id.clone(),
        nodes: nodes.into_iter().map(|n| (n.id.clone(), n)).collect(),
        input,
        output: Contract::typed::<Value>(),
        max_steps: 4,
    }
}
fn cron_payload(_: Value) -> Result<Value> {
    let items=["alice","bob","carol"].iter().map(|p| json!({"key":p,"input":{"recipient":format!("user-{p}"),"content":{"text":"Cron fixture notification","conversation":{"kind":"new"}}}})).collect::<Vec<_>>();
    Ok(json!({"items":items}))
}

fn config<S: RunStore + StateStore + 'static>(
    store: Arc<S>,
    provider: Arc<Provider>,
) -> ApplicationConfig<'static, Arc<S>> {
    let mut c = ApplicationConfig::new(store.clone());
    c.runtime.application = "notifications-test".into();
    c.runtime.release = "v1".into();
    c.runtime.operators.insert("operator".into());
    c.conversation_store = Some(store);
    c.surfaces.push(("slack".into(), ChatSurface::Slack));
    let agent = Agent::new("GTM Bot", "Answer with notification context", "fixture").with_policy(
        AgentPolicy {
            surfaces: ["slack".into()].into_iter().collect(),
            short_term_messages: 16,
            ..Default::default()
        },
    );
    c.agents.push(AgentRegistration::Owned {
        key: "gtm".into(),
        agent,
        provider,
        tools: vec![],
    });
    c.notification_sinks
        .push(("notify".into(), NotificationRoute::new("gtm", "slack")));
    c.workflows.push((
        "delivery".into(),
        graph(
            "delivery",
            vec![node(
                "send",
                ComponentCall::Delivery {
                    sink: "notify".into(),
                },
                Transition::End,
            )],
            Contract::typed::<DeliveryInput>(),
        ),
    ));
    c.workflows.push((
        "batch".into(),
        graph(
            "batch",
            vec![
                node(
                    "prepare",
                    ComponentCall::NotificationBatch {
                        sink: "notify".into(),
                    },
                    Transition::Next("fan".into()),
                ),
                node(
                    "fan",
                    ComponentCall::FanOut {
                        workflow: "delivery".into(),
                        options: FanOutOptions::default(),
                    },
                    Transition::End,
                ),
            ],
            Contract::typed::<FanOutInput>(),
        ),
    ));
    let mut chat = graph(
        "chat",
        vec![node(
            "answer",
            ComponentCall::Agent { key: "gtm".into() },
            Transition::End,
        )],
        Contract::typed::<String>(),
    );
    chat.output = Contract::typed::<String>();
    c.workflows.push(("chat".into(), chat));
    c.triggers = vec![
        ("hook".into(), Trigger::Webhook),
        (
            "daily".into(),
            Trigger::Cron {
                expression: "0 0 0 * * * *".into(),
            },
        ),
        ("message".into(), Trigger::UserMessage),
    ];
    c.triggered_workflows = vec![
        TriggeredWorkflow {
            trigger: "hook".into(),
            target: None,
            workflow: "batch".into(),
            translate: Ok,
        },
        TriggeredWorkflow {
            trigger: "daily".into(),
            target: None,
            workflow: "batch".into(),
            translate: cron_payload,
        },
        TriggeredWorkflow {
            trigger: "message".into(),
            target: Some("gtm".into()),
            workflow: "chat".into(),
            translate: Ok,
        },
    ];
    c
}
fn seed<S: StateStore>(store: &S) {
    for p in ["alice", "bob", "carol"] {
        store.compare_exchange("runtime_users",&json!(["notifications-test",p]).to_string(),None,json!({"user_id":format!("user-{p}"),"application":"notifications-test","principal":p})).unwrap();
    }
}
fn link<S: RunStore>(app: &Application<'_, S>) {
    for p in ["alice", "bob", "carol"] {
        app.bind_surface_user(
            &VerifiedCaller::new(p).unwrap(),
            "slack",
            "TTEST",
            &format!("U{p}"),
        )
        .unwrap();
    }
}
fn hook<S: RunStore>(
    app: &Application<'_, S>,
    id: &str,
    payload: Value,
    caller: &str,
) -> agent360_application::DispatchResult {
    app.dispatch(
        IncomingEvent {
            trigger: "hook".into(),
            event_id: id.into(),
            target: None,
            surface: None,
            thread: None,
            conversation: None,
            payload,
        },
        &VerifiedCaller::new(caller).unwrap(),
        None,
    )
    .unwrap()
}
fn say<S: RunStore>(
    app: &Application<'_, S>,
    id: &str,
    p: &str,
    thread: &str,
    text: &str,
) -> agent360_application::DispatchResult {
    app.dispatch(
        IncomingEvent {
            trigger: "message".into(),
            event_id: id.into(),
            target: Some("gtm".into()),
            surface: Some("slack".into()),
            thread: Some(thread.into()),
            conversation: None,
            payload: json!(text),
        },
        &VerifiedCaller::new(p).unwrap(),
        None,
    )
    .unwrap()
}
struct Replies;
impl agent360_adapters::slack::SlackDelivery for Replies {
    fn deliver(&self, _: &str, _: &str, _: &Value, _: &str) -> Result<()> {
        Ok(())
    }
}
fn reply_in_slack<S: RunStore>(
    app: &Application<'_, S>,
    id: &str,
    principal: &str,
    thread_ref: &str,
    text: &str,
) -> agent360_application::DispatchResult {
    let (team, channel, thread): (String, String, String) =
        serde_json::from_str(thread_ref).unwrap();
    agent360_adapters::incoming::api::slack::SlackAdapter {
        surface: "slack".into(),
        trigger: "message".into(),
    }
    .handle(
        app,
        agent360_adapters::slack::SlackMessage {
            event_id: id.into(),
            message_ts: Some("100.0".into()),
            team,
            external_user: format!("U{principal}"),
            channel,
            thread,
            agent: "gtm".into(),
            content: json!(text),
        },
        &VerifiedCaller::new(principal).unwrap(),
        None,
        &Replies,
    )
    .unwrap()
}
#[test]
fn webhook_existing_and_new_notifications_are_replyable_after_sqlite_restart() {
    let path = std::env::temp_dir().join(format!(
        "notifications-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    let provider = Arc::new(Provider::default());
    let transport = Arc::new(Transport::default());
    let (parent, alice_id, bob_id, bob_thread);
    {
        let store = Arc::new(SqliteStore::open(&path).unwrap());
        seed(store.as_ref());
        let mut app = Application::from_config(config(store, provider.clone())).unwrap();
        link(&app);
        app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())
            .unwrap();
        let alice_thread = json!(["TTEST", "DUalice", "1.0"]).to_string();
        alice_id = say(
            &app,
            "initial",
            "alice",
            &alice_thread,
            "Initial conversation",
        )
        .conversation
        .unwrap();
        let payload = json!({"items":[{"key":"existing","input":{"recipient":"user-alice","content":{"text":"Existing conversation notification","conversation":{"kind":"existing","conversation_id":alice_id}}}},{"key":"new","input":{"recipient":"user-bob","content":{"text":"New notification for follow-up","conversation":{"kind":"new"}}}}]});
        parent = hook(&app, "notify", payload.clone(), "operator").run.id;
        app.resume_pending().unwrap();
        assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Succeeded);
        let sends = transport.0.lock().unwrap();
        assert_eq!(sends.len(), 2);
        let (_, receipt) = sends
            .values()
            .find(|(r, _)| r.recipient == "user-bob")
            .unwrap();
        bob_id = receipt.metadata["conversation_id"]
            .as_str()
            .unwrap()
            .to_owned();
        bob_thread = receipt.metadata["thread_ref"].as_str().unwrap().to_owned();
        drop(sends);
        let alice = app
            .conversation(&VerifiedCaller::new("alice").unwrap(), &alice_id)
            .unwrap();
        assert_eq!(
            alice
                .messages
                .iter()
                .filter(|m| m.content == "Existing conversation notification")
                .count(),
            1
        );
        assert_eq!(hook(&app, "notify", payload, "operator").run.id, parent);
        assert_eq!(transport.0.lock().unwrap().len(), 2);
    }
    let store = Arc::new(SqliteStore::open(&path).unwrap());
    let mut app = Application::from_config(config(store, provider.clone())).unwrap();
    app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())
        .unwrap();
    let reply = reply_in_slack(
        &app,
        "follow-up",
        "bob",
        &bob_thread,
        "What does this notification mean?",
    );
    assert_eq!(reply.run.status, RunStatus::Succeeded);
    assert_eq!(reply.conversation.as_deref(), Some(bob_id.as_str()));
    assert!(
        provider
            .0
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .iter()
            .any(|m| m.text_content().contains("New notification for follow-up"))
    );
    assert!(
        app.conversation(&VerifiedCaller::new("carol").unwrap(), &bob_id)
            .is_err()
    );
    assert_eq!(
        app.conversation(&VerifiedCaller::new("bob").unwrap(), &bob_id)
            .unwrap()
            .messages
            .iter()
            .filter(|m| m.content == "New notification for follow-up")
            .count(),
        1
    );
    let _ = std::fs::remove_file(path);
}
#[test]
fn cron_delivers_to_three_fixture_users_and_invalid_batch_sends_nothing() {
    use agent360_core::telemetry as t;
    #[derive(Default)]
    struct Capture(Mutex<Vec<t::Signal>>);
    impl t::TelemetrySink for Capture {
        fn record(&self, signal: t::Signal) {
            if matches!(
                signal.operation,
                t::TOOL | t::STEP | t::DELIVERY | t::WORKFLOW | t::DISPATCH
            ) {
                self.0.lock().unwrap().push(signal)
            }
        }
    }
    let capture = Arc::new(Capture::default());
    assert!(t::install(capture.clone()).is_ok());

    let store = Arc::new(MemoryRunStore::default());
    seed(store.as_ref());
    let transport = Arc::new(Transport::default());
    let mut app = Application::from_config(config(store, Arc::new(Provider::default()))).unwrap();
    link(&app);
    let good = cron_payload(Value::Null).unwrap();
    assert_eq!(
        hook(&app, "unbound", good.clone(), "operator").run.status,
        RunStatus::Failed
    );
    app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())
        .unwrap();
    assert_eq!(
        hook(&app, "unauthorized", good.clone(), "alice").run.status,
        RunStatus::Failed
    );
    let mut invalid = good;
    invalid["items"][1]["input"]["recipient"] = json!("missing");
    assert_eq!(
        hook(&app, "invalid", invalid, "operator").run.status,
        RunStatus::Failed
    );
    assert!(transport.0.lock().unwrap().is_empty());
    let parent = app.tick(0).unwrap().remove(0).run;
    assert_eq!(parent.status, RunStatus::Paused);
    app.resume_pending().unwrap();
    assert_eq!(
        app.graph_run(&parent.id).unwrap().status,
        RunStatus::Succeeded
    );
    assert_eq!(transport.0.lock().unwrap().len(), 3);
    {
        let context = app.run_trace_context(&parent.id).unwrap();
        let signals = capture.0.lock().unwrap();
        let spans = signals
            .iter()
            .filter(|s| s.context.trace_id == context.trace_id)
            .collect::<Vec<_>>();
        assert!(
            spans
                .iter()
                .any(|s| s.operation == t::WORKFLOW && s.outcome == t::PAUSED)
        );
        assert_eq!(
            spans
                .iter()
                .filter(|s| s.operation == t::DELIVERY && s.outcome == t::SUCCESS)
                .count(),
            3
        );
    }
    assert!(app.tick(0).unwrap().is_empty());
    assert_eq!(
        app.child_runs(
            &parent.id,
            &VerifiedCaller::new("operator").unwrap(),
            0,
            128
        )
        .unwrap()
        .children
        .len(),
        3
    );
}

struct AfterSendCrash {
    transport: Arc<Transport>,
    once: std::sync::atomic::AtomicBool,
}
impl DeliverySink for AfterSendCrash {
    fn recorded(&self, r: &DeliveryRequest) -> Result<Option<DeliveryOutcome>> {
        self.transport.recorded(r)
    }
    fn send(&self, r: &DeliveryRequest, c: &Invocation) -> Result<DeliveryOutcome> {
        let outcome = self.transport.send(r, c)?;
        assert!(
            !self.once.swap(false, std::sync::atomic::Ordering::SeqCst),
            "simulated crash after confirmed receipt before history"
        );
        Ok(outcome)
    }
}
#[test]
fn confirmed_notification_becomes_replyable_even_if_root_stopped_after_crash() {
    let path = std::env::temp_dir().join(format!(
        "notification-crash-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    let transport = Arc::new(Transport::default());
    let provider = Arc::new(Provider::default());
    let parent;
    {
        let store = Arc::new(SqliteStore::open(&path).unwrap());
        seed(store.as_ref());
        let mut app = Application::from_config(config(store, provider.clone())).unwrap();
        link(&app);
        app.bind_notification_transport(
            "gtm",
            "slack",
            "TTEST",
            Arc::new(AfterSendCrash {
                transport: transport.clone(),
                once: std::sync::atomic::AtomicBool::new(true),
            }),
        )
        .unwrap();
        let mut payload = cron_payload(Value::Null).unwrap();
        payload["items"].as_array_mut().unwrap().truncate(1);
        parent = hook(&app, "crash", payload, "operator").run.id;
        assert!(app.resume_pending().is_err());
    }
    let store = Arc::new(SqliteStore::open(&path).unwrap());
    let mut app = Application::from_config(config(store, provider.clone())).unwrap();
    app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())
        .unwrap();
    app.cancel_run(&parent, &VerifiedCaller::new("operator").unwrap())
        .unwrap();
    app.resume_pending().unwrap();
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Cancelled);
    let sends = transport.0.lock().unwrap();
    assert_eq!(sends.len(), 1);
    let (_, receipt) = sends.values().next().unwrap();
    let thread = receipt.metadata["thread_ref"].as_str().unwrap().to_owned();
    let id = receipt.metadata["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    drop(sends);
    assert_eq!(
        reply_in_slack(&app, "reply-after-crash", "alice", &thread, "Tell me more")
            .conversation
            .as_deref(),
        Some(id.as_str())
    );
    assert!(
        provider
            .0
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .iter()
            .any(|m| m.text_content().contains("Cron fixture notification"))
    );
    assert_eq!(transport.0.lock().unwrap().len(), 1);
    let _ = std::fs::remove_file(path);
}

struct Identity;
impl agent360_adapters::incoming::api::http::IdentityVerifier for Identity {
    fn verify(&self, headers: &axum::http::HeaderMap) -> Result<VerifiedCaller> {
        if headers
            .get("authorization")
            .is_some_and(|h| h == "Bearer fixture")
        {
            VerifiedCaller::new("operator")
        } else {
            Err(agent360_core::Error("unauthorized".into()))
        }
    }
}
#[tokio::test]
async fn running_api_recovers_webhook_children_without_enabling_cron() {
    exercise_notification_api(false).await;
}
#[tokio::test]
async fn direct_sdk_webhook_recovers_and_deduplicates_keyed_recipients() {
    exercise_notification_api(true).await;
}
async fn exercise_notification_api(direct: bool) {
    let store = Arc::new(MemoryRunStore::default());
    seed(store.as_ref());
    let transport = Arc::new(Transport::default());
    let mut cfg = config(store, Arc::new(Provider::default()));
    let trigger = if direct {
        cfg.notification_webhooks
            .push(agent360_application::messaging::NotificationWebhook {
                trigger: "notification-test".into(),
                sink: "notify".into(),
                limit: 16,
                previous: vec![],
            });
        "notification-test"
    } else {
        "hook"
    };
    let mut app = Application::from_config(cfg).unwrap();
    link(&app);
    app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())
        .unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut api = agent360_adapters::incoming::api::http::ApiConfig::new(addr, Arc::new(Identity));
    api.scheduling = false;
    let worker =
        tokio::spawn(async move { agent360_application::ApiAdapter::start(api, app).await });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    for _ in 0..100 {
        if client
            .get(format!("http://{addr}/health"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let payload = json!({"event_id":"after-startup","payload":cron_payload(Value::Null).unwrap()});
    let response: Value = client
        .post(format!("http://{addr}/v1/webhooks/{trigger}"))
        .bearer_auth("fixture")
        .json(&payload)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let root = response["run"]["id"].as_str().unwrap();
    let mut succeeded = false;
    for _ in 0..200 {
        let run: Value = client
            .get(format!("http://{addr}/v1/runs/{root}"))
            .bearer_auth("fixture")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if run["status"] == "succeeded" {
            succeeded = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        succeeded,
        "API maintenance must execute newly queued webhook children"
    );
    assert_eq!(transport.0.lock().unwrap().len(), 3);
    let repeat: Value = client
        .post(format!("http://{addr}/v1/webhooks/{trigger}"))
        .bearer_auth("fixture")
        .json(&payload)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(repeat["run"]["id"], root);
    if direct {
        assert_eq!(
            repeat["run"]["workflow"],
            "sdk.notify-group.notification-test"
        );
        let children = repeat["run"]["output"]["children"].as_array().unwrap();
        assert_eq!(children.len(), 3);
        for (result, name) in children.iter().zip(["alice", "bob", "carol"]) {
            assert_eq!(result["key"], name);
            assert_eq!(result["content"]["text"], "Cron fixture notification");
            assert!(result["content"]["a2ui"].is_array());
        }
    }
    assert_eq!(transport.0.lock().unwrap().len(), 3);
    worker.abort();
    let _ = worker.await;
}

#[test]
fn sdk_proactive_webhook_and_cron_use_verified_bindings() -> Result<()> {
    use agent360_application::messaging::{
        Content, Destination, Kind, MessagingTask, Mode, Notice,
    };
    fn notices(_: Value) -> Result<Value> {
        Ok(json!(["alice", "bob"].map(|p| Notice::new(
            Destination::new_conversation(format!("user-{p}")),
            Content::text("Daily Sales digest")
        ))))
    }
    let store = Arc::new(MemoryRunStore::default());
    seed(store.as_ref());
    let mut cfg = config(store, Arc::new(Provider::default()));
    for (id, kind, input) in [
        ("batch", Kind::NotifyGroup, Contract::typed::<Vec<Notice>>()),
        ("delivery", Kind::Notify, Contract::typed::<Notice>()),
    ] {
        let node = MessagingTask {
            delivery_input: false,
            keyed_child: None,
            kind,
            sink: "notify".into(),
            max: if kind == Kind::Notify { 1 } else { 2 },
            mode: Mode::Auto,
            producer: None,
        }
        .node("notify".into());
        let output = node.output.clone();
        let mut workflow = graph(id, vec![node], input);
        workflow.output = output;
        cfg.workflows.iter_mut().find(|(k, _)| k == id).unwrap().1 = workflow;
    }
    cfg.triggered_workflows
        .iter_mut()
        .find(|r| r.trigger == "daily")
        .unwrap()
        .translate = notices;
    cfg.triggered_workflows
        .iter_mut()
        .find(|r| r.trigger == "hook")
        .unwrap()
        .workflow = "delivery".into();
    let mut app = Application::from_config(cfg)?;
    link(&app);
    let transport = Arc::new(Transport::default());
    let plain = json!(Notice::new(
        Destination::new_conversation("user-alice"),
        Content::text("hello")
    ));
    assert_eq!(
        hook(&app, "unbound", plain.clone(), "operator").run.status,
        RunStatus::Failed
    );
    app.bind_notification_transport("gtm", "slack", "TTEST", transport.clone())?;
    assert_eq!(
        hook(&app, "denied", plain.clone(), "bob").run.status,
        RunStatus::Failed
    );
    let hello = hook(&app, "hello", plain, "operator").run;
    assert_eq!(hello.status, RunStatus::Succeeded);
    let pair = &hello.output.as_ref().unwrap()["content"];
    assert_eq!(pair["text"], "hello");
    assert!(pair["a2ui"].is_array());
    let (target, receipt) = transport.0.lock().unwrap().values().next().unwrap().clone();
    for user in ["user-alice", "user-bob"] {
        let existing = json!({"destination":{"recipient":user,"conversation":{"kind":"existing","conversation_id":receipt.metadata["conversation_id"]}},"content":"follow up"});
        assert_eq!(
            hook(&app, user, existing, "operator").run.status,
            RunStatus::Failed
        );
    }
    assert_eq!(transport.0.lock().unwrap().len(), 1);
    assert_eq!(target.content["text"], pair["text"]);
    assert_eq!(target.content["a2ui"], pair["a2ui"]);
    assert_eq!(target.content["ui"]["blocks"][0]["text"]["text"], "hello");
    let batch = app.tick(0)?.remove(0).run;
    app.resume_pending()?;
    assert_eq!(app.graph_run(&batch.id)?.status, RunStatus::Succeeded);
    assert!(app.tick(0)?.is_empty());
    let deliveries = transport.0.lock().unwrap();
    assert_eq!(deliveries.len(), 3);
    let mut sales = vec![];
    let mut conversations = std::collections::BTreeSet::new();
    for (request, receipt) in deliveries.values() {
        let target: ResolvedNotification = serde_json::from_value(request.content.clone()).unwrap();
        assert!(target.thread_ref.is_none());
        assert!(conversations.insert(target.conversation_id));
        assert!(
            receipt.metadata["thread_ref"]
                .as_str()
                .unwrap()
                .contains("DU")
        );
        if target.text == "Daily Sales digest" {
            sales.push(target.principal);
        }
    }
    sales.sort();
    assert_eq!(sales, ["alice", "bob"]); // Carol is also linked but outside Sales.

    Ok(())
}
