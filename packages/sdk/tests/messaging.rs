//! SDK-only offline acceptance. No application-defined GraphTask implementation.
use agent360_sdk::{messaging::*, *};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
struct Fixture;
impl ModelProvider for Fixture {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok(ModelResponse::text(&r.model, "generated"))
    }
}
fn caller() -> VerifiedCaller {
    VerifiedCaller::new("alice").unwrap()
}
fn event(id: &str, surface: &str, input: Value) -> IncomingEvent {
    IncomingEvent {
        trigger: "user-message".into(),
        target: Some("sales".into()),
        surface: Some(surface.into()),
        thread: Some(match surface {
            "slack" => json!(["T", "D", "1"]).to_string(),
            _ => "private".into(),
        }),
        event_id: id.into(),
        payload: input,
        conversation: None,
    }
}
fn app(graph: Graph) -> Result<Application<'static, Arc<MemoryRunStore>>> {
    with_store(graph, Arc::new(MemoryRunStore::default()))
}
fn with_store<S: StateStore + RunStore + 'static>(
    graph: Graph,
    store: Arc<S>,
) -> Result<Application<'static, Arc<S>>> {
    scoped(graph, store, Workspace::default())
}
fn scoped<S: StateStore + RunStore + 'static>(
    graph: Graph,
    store: Arc<S>,
    workspace: Workspace,
) -> Result<Application<'static, Arc<S>>> {
    configured(graph, store, workspace, true)
}
fn configured<S: StateStore + RunStore + 'static>(
    graph: Graph,
    store: Arc<S>,
    workspace: Workspace,
    replay: bool,
) -> Result<Application<'static, Arc<S>>> {
    let mut c = ApplicationConfig::new(store.clone());
    c.runtime.resumable_streams = replay;
    let reg = AgentBuilder::new("sales")
        .instructions("safe")
        .model(Model::new(Fixture, "fixture"))
        .build()?
        .registration();
    MessageAgent::new(reg)
        .surface(("web".into(), ChatSurface::Web))
        .surface(("slack".into(), ChatSurface::Slack))
        .on_message(&mut c, graph)?;
    c.conversation_store = Some(store);
    c.notification_sinks.push((
        "reminders".into(),
        NotificationRoute::new("sales", "slack").allow_sender("service"),
    ));
    c.workflows.push((
        "single".into(),
        WorkflowBuilder::new("single")
            .then(notify("send", "reminders"))
            .build()?,
    ));
    c.workflows.push((
        "batch".into(),
        WorkflowBuilder::new("batch")
            .then(notify_group("send", "reminders", 4))
            .build()?,
    ));
    c.notification_sinks.push((
        "inbox".into(),
        NotificationRoute::new("sales", "web").allow_sender("service"),
    ));
    c.workflows.push((
        "inbox_single".into(),
        WorkflowBuilder::new("inbox_single")
            .then(notify("post", "inbox"))
            .build()?,
    ));
    c.workflows.push((
        "inbox_batch".into(),
        WorkflowBuilder::new("inbox_batch")
            .then(notify_group("post", "inbox", 2))
            .build()?,
    ));
    let mut app = Application::from_config_in(c, workspace)?;
    app.bind_surface_user(&caller(), "slack", "T", "U1")?;
    app.set_private_reply_policy(|a, s, t, p| {
        a == "sales" && s == "slack" && p == "alice" && t == r#"["T","D","1"]"#
    });
    app.set_shared_reply_policy(|a, s, t, _| {
        a == "sales"
            && ((s == "slack" && t == r#"["T","C","1"]"#) || (s == "web" && t == "approved"))
    });
    app.register_message_action("details", |_, _| Ok(()))?;
    Ok(app)
}
fn frames() -> Vec<Value> {
    vec![
        json!({"version":"1.0","createSurface":{"surfaceId":"lead","catalogId":content::BASIC,"components":[
 {"id":"root","component":"Card","child":"row"},{"id":"row","component":"Column","children":["title","seats","open"]},
 {"id":"title","component":"Text","text":"Acme"},{"id":"seats","component":"Text","text":{"@path":"/seats"}},
 {"id":"open","component":"Button","child":"label","action":{"event":{"name":"details"}}},{"id":"label","component":"Text","text":"View details"}],"dataModel":{"seats":"12"}}}),
        json!({"version":"1.0","updateDataModel":{"surfaceId":"lead","path":"/seats","value":"14"}}),
    ]
}
fn card() -> Content {
    Content::a2ui_v1(frames(), "Acme · 14 seats").unwrap()
}
#[test]
fn schemas_and_updates() -> Result<()> {
    let mut region = content::Region::default();
    let messages = frames();
    let first = region.apply(1, messages[0].clone())?.unwrap();
    assert!(first.to_string().contains("12"));
    assert!(region.apply(1, messages[0].clone())?.is_none());
    assert!(region.apply(3, messages[1].clone()).is_err());
    let second = region.apply(2, messages[1].clone())?.unwrap();
    assert!(second.to_string().contains("14"));
    region.apply(
        3,
        json!({"version":"1.0","deleteSurface":{"surfaceId":"lead"}}),
    )?;
    assert_eq!(region.snapshot(true)?.unwrap()["deleted"], true);
    assert!(region.apply(4, messages[1].clone()).is_err());
    for (path, value) in [
        ("/version", json!("0.9")),
        ("/createSurface/catalogId", json!("https://untrusted")),
        ("/createSurface/components/0/child", json!("root")),
        ("/createSurface/components/1/children", json!(["missing"])),
        ("/createSurface/components/2/text", json!("<script>")),
        ("/createSurface/components/3/text", json!({"@call":"run"})),
        (
            "/createSurface/components/4/action",
            json!({"functionCall":{"name":"run"}}),
        ),
    ] {
        let mut broken = messages.clone();
        *broken[0].pointer_mut(path).unwrap() = value;
        assert!(Content::a2ui_v1(broken, "safe").is_err(), "{path}");
    }
    let text = json!("{\"a2ui\":[]}");
    assert_eq!(
        serde_json::from_value::<Content>(text.clone())
            .unwrap()
            .canonical()?
            .a2ui[0]["createSurface"]["components"][0]["text"],
        text
    );
    assert_eq!(
        serde_json::from_value::<Content>(json!(card())).unwrap(),
        card()
    );
    Ok(())
}
#[test]
fn origins_and_actions() -> Result<()> {
    let app = app(WorkflowBuilder::new("flow").then(reply("reply")).build()?)?;
    assert_eq!(app.messaging_definitions().len(), 3);
    let web = app.dispatch(event("e", "web", json!(card())), &caller(), None)?;
    let slack = app.dispatch(event("e", "slack", json!(card())), &caller(), None)?;
    assert_ne!(web.conversation, slack.conversation);
    let content = web.messages[1].content.clone();
    assert_eq!(web.messages.len(), 2);
    let token = content
        .pointer("/ui/root/children/0/children/2/token")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(
        app.message_action(&caller(), "web", "other", token)
            .is_err()
    );
    assert!(
        app.message_action(&VerifiedCaller::new("bob")?, "web", "private", token)
            .is_err()
    );
    app.message_action(&caller(), "web", "private", token)?;
    assert!(
        app.message_action(&caller(), "web", "private", token)
            .is_err()
    );
    let stale = app.dispatch(event("second", "web", json!(card())), &caller(), None)?;
    let old = stale
        .messages
        .last()
        .unwrap()
        .content
        .pointer("/ui/root/children/0/children/2/token")
        .unwrap()
        .as_str()
        .unwrap();
    app.dispatch(event("third", "web", json!(card())), &caller(), None)?;
    assert!(
        app.message_action(&caller(), "web", "private", old)
            .is_err()
    );
    let payload = slack.messages[1].content.clone();
    assert_eq!(payload["text"], "Acme · 14 seats");
    assert_eq!(payload["ui"]["blocks"][2]["type"], "actions");
    assert_ne!(payload["ui"]["blocks"][2]["elements"][0]["value"], token);
    assert_eq!(
        app.dispatch(event("e", "web", json!(card())), &caller(), None)?
            .messages
            .len(),
        2
    );
    Ok(())
}
fn produce(_: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
    emit(Content::text("Hi "))?;
    emit(Content::text("there"))
}
fn ui(_: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
    for (m, seats) in frames().into_iter().zip([12, 14]) {
        emit(Content::Ui(Card {
            a2ui: vec![m],
            fallback: format!("Acme · {seats} seats"),
            allow_text: false,
        }))?;
    }
    Ok(())
}
#[test]
fn disabled_replay_keeps_generation_without_a_journal() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let open = |enabled| {
        configured(
            WorkflowBuilder::new("flow")
                .then(reply("reply").producer(produce))
                .build()?,
            store.clone(),
            Workspace::default(),
            enabled,
        )
    };
    let mut app = open(false)?;
    let turn = app.dispatch_stream(
        event("private-event", "web", json!("hi")),
        &caller(),
        None,
        None,
    )?;
    assert_eq!(turn.messages.last().unwrap().content["text"], "Hi there");
    assert!(app.observe_output(&turn.run.id, &caller(), None).is_err());
    assert!(
        open(true)?
            .message_frames(&caller(), &turn.run.id, 0)?
            .is_empty()
    );
    app.bind_notification_transport("sales", "web", "test", Arc::new(Sink::default()))?;
    let user = app
        .bind_surface_user(&caller(), "web", "test", "U1")?
        .user_id;
    let notice = Notice::new(
        Destination::new_conversation(user),
        Content::text("private"),
    );
    let run = app.run_workflow(
        "inbox_single",
        "hidden-result",
        json!(notice),
        Invocation {
            caller: "service".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(run.status, RunStatus::Succeeded);
    let service = VerifiedCaller::new("service")?;
    assert!(app.observe_output(&run.id, &service, None).is_err());
    assert!(
        !open(true)?
            .observe_output(&run.id, &service, None)?
            .frames
            .is_empty()
    );
    Ok(())
}
#[test]
fn streams_and_groups() -> Result<()> {
    let private = app(WorkflowBuilder::new("flow")
        .then(reply("reply").producer(produce))
        .build()?)?;
    let turn = private.dispatch_stream(event("e", "web", json!("hi")), &caller(), None, None)?;
    let page = private.observe_output(&turn.run.id, &caller(), None)?;
    assert!(page.idle() && !page.gap);
    assert!(
        private
            .observe_output(&turn.run.id, &caller(), Some(page.cursor.clone()))?
            .frames
            .is_empty()
    );
    assert!(
        private
            .observe_output(
                &turn.run.id,
                &VerifiedCaller::new("bob")?,
                Some(page.cursor)
            )
            .is_err()
    );
    let streamed = private.message_frames(&caller(), &turn.run.id, 0)?;
    assert_eq!(streamed[0]["content"]["text"], "Hi ");
    assert_eq!(streamed[1]["content"]["text"], "Hi there");
    assert_eq!(
        turn.run
            .steps
            .values()
            .next()
            .unwrap()
            .output
            .as_ref()
            .unwrap()["content"]["text"],
        "Hi there"
    );
    assert_eq!(
        reply_content(&turn.run)["a2ui"][1]["updateComponents"]["components"][0]["text"],
        "Hi there"
    );
    assert_eq!(
        private.message_frames(&caller(), &turn.run.id, 1)?[0]["content"]["a2ui"][0]["updateComponents"]
            ["components"][0]["text"],
        "Hi there"
    );
    assert!(
        private
            .message_frames(&VerifiedCaller::new("bob")?, &turn.run.id, 0)
            .is_err()
    );
    let direct = private.dispatch(event("f", "slack", json!("hi")), &caller(), None)?;
    assert_eq!(direct.run.output.unwrap()["effective"], "final");
    let mut group = app(WorkflowBuilder::new("g")
        .then(reply("share").producer(ui))
        .build()?)?;
    let dm = group.dispatch(event("p", "web", json!("hi")), &caller(), None)?;
    assert!(!dm.run.context.shared_reply);
    let mut shared = event("s", "slack", json!("hi"));
    shared.thread = Some(json!(["T", "C", "1"]).to_string());
    let same_step = private.dispatch(shared.clone(), &caller(), None)?;
    assert!(same_step.run.context.shared_reply);
    let mut denied = shared.clone();
    denied.thread = Some(json!(["T", "unapproved", "2"]).to_string());
    assert!(private.dispatch(denied, &caller(), None).is_err());
    let slack = group.dispatch(shared, &caller(), None)?;
    assert_eq!(slack.messages.len(), 2);
    assert_eq!(
        slack.messages[1].content.clone()["ui"]["blocks"][1]["text"]["text"],
        "14"
    );
    let mut shared = event("g", "web", json!("hi"));
    shared.thread = Some("approved".into());
    let run = group
        .dispatch_stream(shared.clone(), &caller(), None, None)?
        .run;
    assert!(run.context.shared_reply);
    let updates = group.message_frames(&caller(), &run.id, 0)?;
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0]["content"]["text"], "Acme · 12 seats");
    assert_eq!(updates[1]["content"]["text"], "Acme · 14 seats");
    assert_eq!(reply_content(&run)["text"], updates[1]["content"]["text"]);
    assert_eq!(reply_content(&run)["a2ui"], json!(frames()));
    assert!(Content::a2ui_v1(frames(), "  ").is_err());
    group.set_shared_reply_policy(|_, _, _, _| false);
    assert!(group.dispatch(shared, &caller(), None).is_err());
    assert!(group.message_frames(&caller(), &run.id, 0).is_err());
    let required = app(WorkflowBuilder::new("r")
        .then(reply("reply").mode(Mode::StreamRequired))
        .build()?)?;
    let result = required.dispatch(event("r", "web", json!("final")), &caller(), None)?;
    assert_eq!(result.run.status, RunStatus::Failed);
    assert_eq!(result.messages.len(), 1);
    Ok(())
}
#[derive(Default)]
struct Sink(Mutex<Vec<DeliveryRequest>>);
impl DeliverySink for Sink {
    fn send(&self, r: &DeliveryRequest, c: &Invocation) -> Result<DeliveryOutcome> {
        assert_eq!(c.caller, "service");
        let mut sends = self.0.lock().unwrap();
        sends.push(r.clone());
        let id = sends.len().to_string();
        let thread = json!(["T", format!("D{}", r.content["external_user"]), id]).to_string();
        Ok(DeliveryOutcome::Delivered {
            receipt: DeliveryReceipt {
                id,
                metadata: json!({"thread_ref":thread}),
            },
        })
    }
}
#[test]
fn isolated_batch() -> Result<()> {
    let mut app = app(WorkflowBuilder::new("flow").then(reply("reply")).build()?)?;
    let sink = Arc::new(Sink::default());
    app.bind_notification_transport("sales", "slack", "T", sink.clone())?;
    let alice = app.ensure_user(&caller())?.user_id;
    let bob = app
        .bind_surface_user(&VerifiedCaller::new("bob")?, "slack", "T", "U2")?
        .user_id;
    let notice = |user: &str| Notice::new(Destination::new_conversation(user), card());
    let run = |flow: &str, id: &str, input| {
        app.run_workflow(
            flow,
            id,
            input,
            Invocation {
                caller: "service".into(),
                ..Default::default()
            },
        )
    };
    for (i, bad) in [
        json!([notice(&alice)]),
        json!([notice(&alice), notice(&alice)]),
        json!([notice(&alice), notice("foreign")]),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            run("batch", &format!("bad{i}"), bad)?.status,
            RunStatus::Failed
        );
    }
    assert!(sink.0.lock().unwrap().is_empty());
    let one = run("single", "one", json!(notice(&alice)))?;
    assert_eq!(one.status, RunStatus::Succeeded);
    let pair = json!({"text":"Acme · 14 seats","a2ui":frames()});
    assert_eq!(
        one.steps.values().next().unwrap().output.as_ref().unwrap()["content"],
        pair
    );
    let sent = run("batch", "two", json!([notice(&alice), notice(&bob)]))?;
    let sent = if sent.status == RunStatus::Paused {
        app.resume_pending()?;
        app.graph_run(&sent.id)?
    } else {
        sent
    };
    assert_eq!(sent.status, RunStatus::Succeeded, "{:?}", sent);
    let sends = sink.0.lock().unwrap();
    assert_eq!(sends.len(), 3);
    for request in sends.iter() {
        assert_eq!(request.content["text"], pair["text"]);
        assert_eq!(request.content["a2ui"], pair["a2ui"]);
    }
    for index in 0..2 {
        assert_eq!(
            sent.output.as_ref().unwrap()["children"][index]["content"],
            pair
        );
    }
    assert_ne!(sends[1].recipient, sends[2].recipient);
    assert_ne!(sends[1].content["ui"], sends[2].content["ui"]);
    Ok(())
}

#[test]
fn converters_are_replaceable() -> Result<()> {
    struct Custom;
    impl SurfaceConverter for Custom {
        fn convert(&self, v: &Validated<'_>) -> Result<Value> {
            let mut tree = ReactWeb.convert(v)?;
            tree["theme"] = json!("custom");
            Ok(tree)
        }
    }
    let original = card();
    let snapshot = original.clone();
    let mut app = app(WorkflowBuilder::new("flow").then(reply("reply")).build()?)?;
    let blocks = preview(&original, &Slack)?;
    assert_eq!(blocks["text"], "Acme · 14 seats");
    assert!(blocks["blocks"].is_array());
    assert!(preview(&Content::from("@here".to_string()), &Slack).is_err());
    app.set_surface_converter("web", Custom)?;
    assert_eq!(
        preview(&original, app.surface_converter("web")?)?["theme"],
        "custom"
    );
    assert_eq!(original, snapshot);
    Ok(())
}

#[test]
fn discovery_and_bounds() -> Result<()> {
    let empty = Application::from_config(ApplicationConfig::new(MemoryRunStore::default()))?;
    let defs = empty.messaging_definitions();
    assert_eq!(defs.len(), 3);
    assert!(
        defs.iter()
            .all(|d| d["origin"] == "sdk" && d["available"] == false)
    );
    let configured = app(WorkflowBuilder::new("flow").then(reply("reply")).build()?)?;
    for (a, b) in configured.messaging_definitions().iter().zip(defs) {
        assert_eq!(a["id"], b["id"]);
    }
    assert!(
        app(WorkflowBuilder::new("flow")
            .then(notify_group("send", "reminders", 17))
            .build()?)
        .is_err()
    );
    assert!(Content::text("x".repeat(3001)).canonical().is_err());
    assert!(Content::a2ui_v1(vec![frames()[0].clone(); 65], "many").is_err());
    assert!(
        serde_json::from_value::<Notice>(
            json!({"destination":{"channel":"untrusted"},"content":"test"})
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn stable_identity_and_invalid_assembly() -> Result<()> {
    let typed = WorkflowBuilder::new("typed")
        .then(reply("end").text())
        .build()?;
    let tested = app(typed)?;
    let typed_turn = tested.dispatch(event("typed", "web", json!("hello")), &caller(), None)?;
    assert_eq!(
        reply_content(&typed_turn.run)["a2ui"][0]["createSurface"]["components"][0]["text"],
        "hello"
    );
    let mut graph = WorkflowBuilder::new("wrong").then(reply("end")).build()?;
    graph.nodes.get_mut("end").unwrap().effect = Effect::Pure;
    assert!(app(graph).is_err());
    let spoof = WorkflowBuilder::new("spoof")
        .then(reply("end").definition("sdk.notify"))
        .build();
    assert!(spoof.is_err());
    let wrong = WorkflowBuilder::new("wrong")
        .then(notify("send", "missing"))
        .build()?;
    assert!(app(wrong).is_err());
    Ok(())
}

#[test]
fn frames_visible_while_producer_is_blocked() -> Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    static READY: AtomicBool = AtomicBool::new(false);
    static RELEASE: AtomicBool = AtomicBool::new(false);
    fn gated(input: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
        emit(Content::text("first"))?;
        READY.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(4);
        while !RELEASE.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        emit(Content::text(input))
    }
    let tested = app(WorkflowBuilder::new("early")
        .then(reply("reply").producer(gated))
        .build()?)?;
    let turn = event("early", "web", json!(" second"));
    std::thread::scope(|scope| -> Result<()> {
        let worker = scope.spawn(|| tested.dispatch_stream(turn.clone(), &caller(), None, None));
        let deadline = Instant::now() + Duration::from_secs(3);
        while !READY.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        let current = tested.delivery_run(&turn, &caller())?.unwrap();
        let first = tested.message_frames(&caller(), &current.id, 0)?;
        let waiting = !worker.is_finished();
        RELEASE.store(true, Ordering::Release);
        let result = worker.join().unwrap()?;
        assert!(waiting);
        assert_eq!(first.len(), 1);
        assert_eq!(result.run.status, RunStatus::Succeeded);
        assert_eq!(tested.message_frames(&caller(), &current.id, 1)?.len(), 1);
        assert!(tested.message_frames(&caller(), &current.id, 2)?.is_empty());
        Ok(())
    })
}

#[test]
fn partial_stream_invalid_frame_and_fallback() -> Result<()> {
    fn bad(_: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
        emit(Content::text("one"))?;
        emit(Content::text("<script>"))
    }
    let broken = app(WorkflowBuilder::new("bad")
        .then(reply("reply").producer(bad))
        .build()?)?;
    let turn = broken.dispatch_stream(event("fail", "web", json!("go")), &caller(), None, None)?;
    assert_eq!(turn.run.status, RunStatus::Failed);
    assert_eq!(turn.messages.len(), 1);
    assert_eq!(broken.message_frames(&caller(), &turn.run.id, 0)?.len(), 1);
    struct Unsupported;
    impl SurfaceConverter for Unsupported {
        fn convert(&self, _: &Validated<'_>) -> Result<Value> {
            Err(Error("unsupported".into()))
        }
    }
    let mut client = app(WorkflowBuilder::new("fallback")
        .then(reply("reply"))
        .build()?)?;
    client.set_surface_converter("web", Unsupported)?;
    let plain = Content::Ui(Content::text("safe").canonical()?).allow_text_fallback();
    let ok = client.dispatch(event("ok", "web", json!(plain)), &caller(), None)?;
    assert_eq!(ok.messages[1].content["ui"]["degraded"], true);
    let fail = client.dispatch(
        event("action", "web", json!(card().allow_text_fallback())),
        &caller(),
        None,
    )?;
    assert_eq!(fail.run.status, RunStatus::Failed);
    Ok(())
}

#[test]
fn revoked_shared_approval_cannot_turn_into_a_private_reply() -> Result<()> {
    let mut client = app(WorkflowBuilder::new("reviewed")
        .then(reply("end").review_if(true, "reviewer"))
        .build()?)?;
    let mut input = event("approved-turn", "web", json!("safe"));
    input.thread = Some("approved".into());
    let waiting = client.dispatch(input.clone(), &caller(), None)?;
    assert!(waiting.run.context.shared_reply);
    let step = waiting.run.steps.keys().next().unwrap();
    client.decide(
        &waiting.run.id,
        step,
        &VerifiedCaller::new("reviewer")?,
        true,
    )?;
    client.set_shared_reply_policy(|_, _, _, _| false);
    assert!(client.resume_workflow(&waiting.run.id).is_err());
    assert!(client.dispatch(input, &caller(), None).is_err());
    assert!(client.graph_run(&waiting.run.id)?.output.is_none());
    Ok(())
}
#[test]
fn approval_then_replay_has_one_reply() -> Result<()> {
    let client = app(WorkflowBuilder::new("reviewed")
        .then(reply("end").review_if(true, "reviewer"))
        .build()?)?;
    let event = event("approval", "web", json!("approved"));
    let waiting = client.dispatch(event.clone(), &caller(), None)?;
    assert_eq!(waiting.run.status, RunStatus::WaitingForApproval);
    let key = waiting.run.steps.keys().next().unwrap();
    assert!(
        client
            .decide(&waiting.run.id, key, &caller(), true)
            .is_err()
    );
    client.decide(
        &waiting.run.id,
        key,
        &VerifiedCaller::new("reviewer")?,
        true,
    )?;
    client.resume_workflow(&waiting.run.id)?;
    for _ in 0..2 {
        let result = client.dispatch(event.clone(), &caller(), None)?;
        assert_eq!(result.messages.len(), 2);
        assert_eq!(result.run.status, RunStatus::Succeeded);
    }
    Ok(())
}
#[test]
fn forward_references_and_foreign_surface() -> Result<()> {
    let mut create = frames()[0].clone();
    let items = create["createSurface"]["components"]
        .as_array_mut()
        .unwrap()
        .split_off(1);
    let mut r = content::Region::default();
    assert!(r.apply(1, create)?.is_none());
    assert!(r.snapshot(true).is_err());
    let mut update =
        json!({"version":"1.0","updateComponents":{"surfaceId":"other","components":items}});
    assert!(r.apply(2, update.clone()).is_err());
    update["updateComponents"]["surfaceId"] = json!("lead");
    assert!(r.apply(2, update)?.is_some());
    assert!(r.snapshot(true)?.is_some());

    Ok(())
}

#[test]
fn slack_limits_and_required_controls() -> Result<()> {
    struct Omit;
    impl SurfaceConverter for Omit {
        fn convert(&self, input: &Validated<'_>) -> Result<Value> {
            Ok(json!(input.summary()))
        }
    }
    assert!(preview(&card().allow_text_fallback(), &Omit).is_err());
    let mut root = frames()[0].clone();
    let mut nodes = vec![
        json!({"component":"Column","id":"root","children":(0..51).map(|i|format!("text{i}")).collect::<Vec<_>>()}),
    ];
    nodes
        .extend((0..51).map(|i| json!({"component":"Text","id":format!("text{i}"),"text":"line"})));
    root["createSurface"]["components"] = json!(nodes);
    let large = Content::a2ui_v1(vec![root], "51 lines")?;
    assert!(preview(&large, &Slack).is_err());
    assert_eq!(
        preview(&large.allow_text_fallback(), &Slack)?["fallback"],
        "51 lines"
    );
    Ok(())
}

#[test]
fn expired_and_revoked_actions_fail_closed() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let mut client = with_store(
        WorkflowBuilder::new("flow").then(reply("end")).build()?,
        store.clone(),
    )?;
    let response = client.dispatch(event("click", "web", json!(card())), &caller(), None)?;
    let token = response.messages[1]
        .content
        .pointer("/ui/root/children/0/children/2/token")
        .unwrap()
        .as_str()
        .unwrap();
    let scope = format!(
        "{}:actions",
        json!(["local", "default", "development", client.application_key()])
    );
    let mut row = store.load(&scope, token)?.unwrap();
    row.value["expires"] = json!(0);
    store.compare_exchange(&scope, token, Some(row.revision), row.value)?;
    assert!(
        client
            .message_action(&caller(), "web", "private", token)
            .is_err()
    );
    let direct = event("slack", "slack", json!(card()));
    let reply = client.dispatch(direct.clone(), &caller(), None)?;
    let token = reply.messages[1].content["ui"]["blocks"][2]["elements"][0]["value"]
        .as_str()
        .unwrap();
    client.set_private_reply_policy(|_, _, _, _| false);
    assert!(
        client
            .message_action(&caller(), "slack", direct.thread.as_ref().unwrap(), token)
            .is_err()
    );
    assert!(
        client
            .message_action(&caller(), "web", "private", "forged")
            .is_err()
    );
    Ok(())
}
#[test]
fn scope_and_concurrent_origins() -> Result<()> {
    let client = app(WorkflowBuilder::new("flow").then(reply("end")).build()?)?;
    let (web, dm) = std::thread::scope(|scope| {
        let web = scope
            .spawn(|| client.dispatch(event("same", "web", json!("private web")), &caller(), None));
        let dm = client.dispatch(
            event("same", "slack", json!("private slack")),
            &caller(),
            None,
        );
        (web.join().unwrap(), dm)
    });
    let (web, dm) = (web?, dm?);
    assert_ne!(web.conversation, dm.conversation);
    assert_eq!(dm.messages[1].content["text"], "private slack");
    let (_, trace) = client.studio_trace(&caller(), &web.run.id)?;
    assert_eq!(trace["messaging"]["input"], "text");
    assert_eq!(trace["messaging"]["effective"], "final");
    assert!(!trace.to_string().contains("private web"));
    assert!(
        client
            .studio_trace(&VerifiedCaller::new("bob")?, &web.run.id)
            .is_err()
    );
    let mut missing = event("none", "web", json!("no"));
    missing.thread = None;
    assert!(client.dispatch(missing, &caller(), None).is_err());
    Ok(())
}
#[test]
fn mixed_delivery_retries_only_failed_recipient() -> Result<()> {
    struct Mixed(Sink, std::sync::atomic::AtomicBool);
    impl DeliverySink for Mixed {
        fn send(&self, r: &DeliveryRequest, c: &Invocation) -> Result<DeliveryOutcome> {
            if r.content["external_user"] == "U2"
                && !self.1.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(DeliveryOutcome::Retryable {
                    message: "rate limited".into(),
                    retry_at_unix_ms: None,
                });
            }
            self.0.send(r, c)
        }
    }
    let mut client = app(WorkflowBuilder::new("flow").then(reply("end")).build()?)?;
    let sink = Arc::new(Mixed(Sink::default(), false.into()));
    client.bind_notification_transport("sales", "slack", "T", sink.clone())?;
    let alice = client.ensure_user(&caller())?.user_id;
    let bob = client
        .bind_surface_user(&VerifiedCaller::new("bob")?, "slack", "T", "U2")?
        .user_id;
    let input = json!([
        Notice::new(Destination::new_conversation(alice), card()),
        Notice::new(Destination::new_conversation(bob), Content::text("Acme"))
    ]);
    let service = VerifiedCaller::new("service")?;
    client.run_workflow(
        "batch",
        "mixed",
        input,
        Invocation {
            caller: "service".into(),
            ..Default::default()
        },
    )?;
    client.resume_pending()?;
    let children = client.child_runs("mixed", &service, 0, 10)?.children;
    let (_, trace) = client.studio_trace(&service, "mixed")?;
    assert_eq!(trace["messaging"]["children"].as_array().unwrap().len(), 2);
    assert_eq!(trace["messaging"]["input"], "mixed");
    assert!(!trace.to_string().contains("Acme"));
    assert!(client.child_runs("mixed", &caller(), 0, 10).is_err());
    let failed = children
        .iter()
        .find(|c| c.status == RunStatus::Failed)
        .unwrap();
    assert!(
        client
            .retry_child("mixed", &failed.run_id, &caller())
            .is_err()
    );
    client.retry_child("mixed", &failed.run_id, &service)?;
    client.resume_pending()?;
    assert!(
        client
            .child_runs("mixed", &service, 0, 10)?
            .children
            .iter()
            .all(|c| c.status == RunStatus::Succeeded)
    );
    assert_eq!(sink.0.0.lock().unwrap().len(), 2);
    Ok(())
}

#[test]
fn bounded_stream_reopens_after_partial_output() -> Result<()> {
    fn overflow(_: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
        for _ in 0..65 {
            emit(Content::text("x"))?;
        }
        Ok(())
    }
    let path = std::env::temp_dir().join(format!(
        "agent360-partial-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || {
        with_store(
            WorkflowBuilder::new("limited")
                .then(reply("respond").producer(overflow))
                .build()?,
            Arc::new(SqliteStore::open(&path)?),
        )
    };
    let turn = event("bounded", "web", json!("go"));
    let first = open()?.dispatch_stream(turn.clone(), &caller(), None, None)?;
    assert_eq!(first.run.status, RunStatus::Failed);
    let client = open()?;
    let gap = client.observe_output(&first.run.id, &caller(), None)?;
    assert!(gap.gap && gap.frames.is_empty());
    assert!(
        open()?
            .observe_output(&first.run.id, &caller(), Some(gap.cursor))?
            .frames
            .is_empty()
    );
    assert_eq!(
        client.message_frames(&caller(), &first.run.id, 63)?.len(),
        1
    );
    assert_eq!(
        client.studio_trace(&caller(), &first.run.id)?.1["messaging"]["effective"],
        "interrupted"
    );
    let again = client.dispatch_stream(turn, &caller(), None, None)?;
    assert_eq!(again.run.id, first.run.id);
    assert_eq!(again.messages.len(), 1);
    assert!(
        client
            .message_frames(&caller(), &first.run.id, 64)?
            .is_empty()
    );
    drop(client);
    std::fs::remove_file(path).unwrap();
    Ok(())
}
#[test]
fn cancelled_stream_cannot_post_final() -> Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    static STARTED: AtomicBool = AtomicBool::new(false);
    static GO: AtomicBool = AtomicBool::new(false);
    fn produce_until_stopped(_: &str, emit: &mut dyn FnMut(Content) -> Result<()>) -> Result<()> {
        emit(Content::text("first"))?;
        STARTED.store(true, Ordering::Release);
        let end = Instant::now() + Duration::from_secs(4);
        while !GO.load(Ordering::Acquire) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        emit(Content::text("never"))
    }
    let path = std::env::temp_dir().join(format!(
        "agent360-control-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || {
        with_store(
            WorkflowBuilder::new("cancel")
                .then(reply("reply").producer(produce_until_stopped))
                .build()?,
            Arc::new(SqliteStore::open(&path)?),
        )
    };
    let client = open()?;
    let reader = open()?;
    let turn = event("cancel", "web", json!("start"));
    std::thread::scope(|scope| -> Result<()> {
        let task = scope.spawn(|| client.dispatch_stream(turn.clone(), &caller(), None, None));
        let end = Instant::now() + Duration::from_secs(3);
        while !STARTED.load(Ordering::Acquire) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        let id = client.delivery_run(&turn, &caller())?.unwrap().id;
        let prefix = reader.observe_output(&id, &caller(), None)?;
        assert_eq!(prefix.frames.len(), 1);
        assert_eq!(prefix.frames[0]["content"]["text"], "first");
        let other = open()?;
        assert_eq!(
            other
                .observe_output(&id, &caller(), Some(prefix.cursor.clone()))?
                .status,
            RunStatus::Running
        );
        assert!(
            other
                .cancel_run(&id, &VerifiedCaller::new("foreign")?)
                .is_err()
        );
        other.cancel_run(&id, &caller())?;
        GO.store(true, Ordering::Release);
        let result = task.join().unwrap()?;
        assert_eq!(result.run.status, RunStatus::Cancelled);
        assert_eq!(result.messages.len(), 1);
        let end = reader.observe_output(&id, &caller(), Some(prefix.cursor))?;
        assert_eq!(end.status, RunStatus::Cancelled);
        assert!(end.frames.is_empty());
        assert_eq!(
            open()?.observe_output(&id, &caller(), None)?.frames,
            prefix.frames
        );
        Ok(())
    })?;
    drop((reader, client));
    std::fs::remove_file(path).unwrap();
    Ok(())
}
#[test]
fn slack_transport_deduplicates_shared_and_private_replies() -> Result<()> {
    use agent360_sdk::api::slack::{SlackAdapter, SlackDelivery, SlackMessage};
    #[derive(Default)]
    struct Posts(Mutex<std::collections::BTreeSet<String>>);
    impl SlackDelivery for Posts {
        fn deliver(&self, channel: &str, thread: &str, content: &Value, key: &str) -> Result<()> {
            assert_eq!(thread, "1");
            assert!(matches!(channel, "C" | "D"));
            assert!(content["ui"]["blocks"].is_array());
            self.0.lock().unwrap().insert(key.to_owned());
            Ok(())
        }
    }
    for (channel, step) in [("D", reply("respond")), ("C", reply("share"))] {
        let client = app(WorkflowBuilder::new("chat").then(step).build()?)?;
        let adapter = SlackAdapter {
            surface: "slack".into(),
            trigger: "user-message".into(),
        };
        let posts = Posts::default();
        for (id, content) in [("text", json!("Acme")), ("card", json!(card()))] {
            let msg = SlackMessage {
                message_ts: None,
                event_id: id.into(),
                team: "T".into(),
                external_user: "U1".into(),
                channel: channel.into(),
                thread: "1".into(),
                agent: "sales".into(),
                content,
            };
            for _ in 0..2 {
                let response = adapter.handle(&client, msg.clone(), &caller(), None, &posts)?;
                assert_eq!(response.messages.len(), 2);
                assert!(reply_content(&response.run)["a2ui"].is_array());
            }
        }
        assert_eq!(posts.0.lock().unwrap().len(), 2);
    }
    Ok(())
}

#[test]
fn tenant_bound_actions_frames_traces_and_recipients() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let open = |name: &str| {
        scoped(
            WorkflowBuilder::new("flow")
                .then(reply("reply").producer(ui))
                .build()?,
            store.clone(),
            Workspace {
                tenant: name.into(),
                ..Default::default()
            },
        )
    };
    let first = open("first")?;
    let mut second = open("second")?;
    let turn =
        first.dispatch_stream(event("tenant", "web", json!("Acme")), &caller(), None, None)?;
    assert_eq!(first.message_frames(&caller(), &turn.run.id, 0)?.len(), 2);
    assert!(second.message_frames(&caller(), &turn.run.id, 0).is_err());
    assert!(second.studio_trace(&caller(), &turn.run.id).is_err());
    let token = turn.messages[1]
        .content
        .pointer("/ui/root/children/0/children/2/token")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(
        second
            .message_action(&caller(), "web", "private", token)
            .is_err()
    );
    let sink = Arc::new(Sink::default());
    second.bind_notification_transport("sales", "slack", "T", sink.clone())?;
    let notices = [&second, &first].map(|app| {
        Notice::new(
            Destination::new_conversation(app.ensure_user(&caller()).unwrap().user_id),
            card(),
        )
    });
    let denied = second.run_workflow(
        "batch",
        "foreign",
        json!(notices),
        Invocation {
            caller: "service".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(denied.status, RunStatus::Failed);
    assert!(sink.0.lock().unwrap().is_empty());
    Ok(())
}
#[test]
fn web_inbox_requires_explicit_transport() -> Result<()> {
    let mut client = app(WorkflowBuilder::new("chat").then(reply("echo")).build()?)?;
    let mut shared = event("team", "web", json!("Acme"));
    shared.thread = Some("approved".into());
    assert_eq!(
        client.dispatch(shared, &caller(), None)?.messages[1].content["ui"]["root"]["text"],
        "Acme"
    );
    let users = [caller(), VerifiedCaller::new("bob")?];
    let notices = users.map(|user| {
        Notice::new(
            Destination::new_conversation(
                client
                    .bind_surface_user(&user, "web", "test", &format!("U{}", user.id()))
                    .unwrap()
                    .user_id,
            ),
            card(),
        )
    });
    let context = Invocation {
        caller: "service".into(),
        ..Default::default()
    };
    assert_eq!(
        client
            .run_workflow(
                "inbox_single",
                "disabled",
                json!(notices[0]),
                context.clone()
            )?
            .status,
        RunStatus::Failed
    );
    let sink = Arc::new(Sink::default());
    client.bind_notification_transport("sales", "web", "test", sink.clone())?;
    for (i, content) in [card(), Content::text("Acme")].into_iter().enumerate() {
        let values = notices.clone().map(|mut n| {
            n.content = content.clone();
            n
        });
        let one = client.run_workflow(
            "inbox_single",
            &format!("inbox{i}"),
            json!(values[0]),
            context.clone(),
        )?;
        assert_eq!(one.status, RunStatus::Succeeded, "{:?}", one.error);
        let group = client.run_workflow(
            "inbox_batch",
            &format!("group{i}"),
            json!(values),
            context.clone(),
        )?;
        client.resume_pending()?;
        assert_eq!(client.graph_run(&group.id)?.status, RunStatus::Succeeded);
    }
    let sends = sink.0.lock().unwrap();
    assert_eq!(sends.len(), 6);
    for (i, request) in sends.iter().enumerate() {
        assert_eq!(
            request.content["text"],
            if i < 3 { "Acme · 14 seats" } else { "Acme" }
        );
        assert!(request.content["a2ui"].is_array());
    }
    assert_eq!(sends[0].content["ui"]["root"]["kind"], "Card");
    assert_eq!(sends[3].content["ui"]["root"]["kind"], "Text");
    Ok(())
}
#[test]
fn shared_generation_excludes_private_memory() -> Result<()> {
    struct Check;
    impl ModelProvider for Check {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            assert!(!json!(r.messages).to_string().contains("secret-fact"));
            Ok(ModelResponse::text(&r.model, "safe"))
        }
    }
    let store = Arc::new(MemoryRunStore::default());
    let mut c = ApplicationConfig::new(store.clone());
    c.memory_store = Some(store.clone());
    c.conversation_store = Some(store);
    let reg = AgentBuilder::new("sales")
        .model(Model::new(Check, "fixture"))
        .instructions("safe")
        .short_term_memory(10)
        .long_term_memory(LongTermMemory {
            retention_seconds: 3600,
            max_entries: 10,
            retrieve_limit: 10,
            write_after_reply: false,
        })
        .build()?
        .registration();
    let graph = WorkflowBuilder::new("shared-sales")
        .then(TypedStep::agent("generate", &reg, Effect::Idempotent))
        .then(reply("reply").text())
        .build()?;
    MessageAgent::new(reg)
        .surface(("web".into(), ChatSurface::Web))
        .on_message(&mut c, graph)?;
    let mut client = Application::from_config(c)?;
    client.set_shared_reply_policy(|_, _, thread, _| thread == "approved");
    client.remember(
        &caller(),
        "sales",
        "fact",
        "secret-fact",
        unix_time_ms() / 1000,
    )?;
    let mut shared = event("memory", "web", json!("say hello"));
    shared.thread = Some("approved".into());
    let answer = client.dispatch(shared, &caller(), None)?;
    assert_eq!(answer.messages.len(), 2, "{:?}", answer.run.error);
    assert_eq!(answer.messages[1].content["ui"]["root"]["text"], "safe");
    Ok(())
}

#[test]
fn digest_review_twice_sends_once_per_recipient() -> Result<()> {
    let mut app = app(WorkflowBuilder::new("flow").then(reply("reply")).build()?)?;
    let sink = Arc::new(Sink::default());
    app.bind_notification_transport("sales", "slack", "T", sink.clone())?;
    let alice = app.ensure_user(&caller())?.user_id;
    let bob = app
        .bind_surface_user(&VerifiedCaller::new("bob")?, "slack", "T", "U2")?
        .user_id;
    let recipients = vec![alice, bob];
    let digest = builtins::digest(
        "reports",
        "sales",
        builtins::NOTIFY_GROUP,
        "reminders",
        recipients,
        "service",
    )?;
    app.register_workflow("reports", digest)?;
    let r = app.run_workflow(
        "reports",
        "send-digest",
        json!("records"),
        Invocation {
            caller: "service".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(r.status, RunStatus::WaitingForApproval, "{:?}", r.error);
    assert!(sink.0.lock().unwrap().is_empty());
    assert!(app.decide(&r.id, "main/2:send", &caller(), true).is_err());
    app.decide(&r.id, "main/2:send", &VerifiedCaller::new("service")?, true)?;
    app.resume_workflow(&r.id)?;
    app.resume_pending()?;
    let sent = app.resume_workflow(&r.id)?;
    assert_eq!(sent.status, RunStatus::Succeeded, "{:?}", sent.error);
    assert_eq!(sink.0.lock().unwrap().len(), 2);
    Ok(())
}

#[test]
fn guarded_conversation_commits_only_after_output_acceptance() -> Result<()> {
    for deny in [true, false] {
        let store = Arc::new(MemoryRunStore::default());
        let mut config = ApplicationConfig::new(store.clone());
        config.conversation_store = Some(store.clone());
        config.memory_store = Some(store);
        let reg = AgentBuilder::new("sales")
            .model(Model::new(Fixture, "fixture"))
            .instructions("test")
            .short_term_memory(8)
            .processor(guardrails::mask("private-canary|generated")?)
            .processor(move |stage, _: Frame<'_>| {
                if deny && stage == Stage::Output {
                    ProcessorDecision::Deny
                } else {
                    ProcessorDecision::Allow
                }
            })
            .build()?
            .registration();
        let graph = WorkflowBuilder::new("guarded-sales")
            .then(TypedStep::agent("generate", &reg, Effect::Idempotent))
            .then(reply("reply").producer(|text, emit| emit(Content::text(text))))
            .build()?;
        MessageAgent::new(reg)
            .surface(("web".into(), ChatSurface::Web))
            .on_message(&mut config, graph)?;
        let client = Application::from_config(config)?;
        let result = client.dispatch_stream(
            event("guarded", "web", json!("private-canary")),
            &caller(),
            None,
            None,
        )?;
        let output = client.observe_output(&result.run.id, &caller(), None)?;
        let saved = client.conversation(
            &caller(),
            result.run.context.conversation.as_deref().unwrap(),
        )?;
        if deny {
            assert!(output.frames.is_empty());
            assert!(saved.messages.is_empty() && saved.history.is_empty());
        } else {
            assert_eq!(output.frames.len(), 1);
            assert_eq!(
                output.frames[0]["content"]["text"],
                saved.messages[1].content["ui"]["root"]["text"]
            );
            assert_eq!(saved.messages.len(), 2, "{:?}", result.run.error);
            assert_eq!(saved.messages[0].content, "[REDACTED]");
            assert_eq!(
                saved.messages[1].content["ui"]["root"]["text"],
                "[REDACTED]"
            );
        }
    }
    Ok(())
}

#[test]
fn shared_output_expiry_yields_a_scoped_gap() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "agent360-expiry-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || {
        with_store(
            WorkflowBuilder::new("expire")
                .then(reply("respond").producer(produce))
                .build()?,
            Arc::new(SqliteStore::open(&path)?),
        )
    };
    let turn =
        open()?.dispatch_stream(event("expire", "web", json!("go")), &caller(), None, None)?;
    let id = &turn.run.id;
    let page = open()?.observe_output(id, &caller(), None)?;
    assert_eq!(page.frames.len(), 2);
    let store = SqliteStore::open(&path)?;
    let scope = format!("execution:{}", open()?.application_key());
    let mut row = store.load(&scope, id)?.unwrap();
    row.value["created_ms"] = json!(unix_time_ms() - 86_400_001);
    store.compare_exchange(&scope, id, Some(row.revision), row.value)?;
    let expired = open()?.observe_output(id, &caller(), None)?;
    assert!(expired.gap && expired.frames.is_empty());
    assert_eq!(page.cursor, expired.cursor);
    assert!(
        open()?
            .observe_output(id, &VerifiedCaller::new("foreign")?, Some(expired.cursor))
            .is_err()
    );
    drop(store);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn remote_stop_during_inference_discards_late_reply() -> Result<()> {
    use std::sync::mpsc;
    use std::time::Duration;
    struct Slow(mpsc::Sender<()>, Mutex<mpsc::Receiver<()>>);
    impl ModelProvider for Slow {
        fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.send(()).unwrap();
            self.1
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))
                .unwrap();
            Ok(ModelResponse::text(&request.model, "late"))
        }
    }
    let path = std::env::temp_dir().join(format!(
        "agent360-inference-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let (started, wait) = mpsc::channel();
    let open = |rx| {
        let store = Arc::new(SqliteStore::open(&path)?);
        let mut config = ApplicationConfig::new(store.clone());
        config.conversation_store = Some(store.clone());
        config.memory_store = Some(store);
        let reg = AgentBuilder::new("sales")
            .model(Model::new(Slow(started.clone(), Mutex::new(rx)), "fixture"))
            .instructions("test")
            .short_term_memory(8)
            .processor(guardrails::mask("secret")?)
            .build()?
            .registration();
        let graph = WorkflowBuilder::new("remote-stop")
            .then(TypedStep::agent("generate", &reg, Effect::Idempotent))
            .then(reply("reply").producer(|text, emit| emit(Content::text(text))))
            .build()?;
        MessageAgent::new(reg)
            .surface(("web".into(), ChatSurface::Web))
            .on_message(&mut config, graph)?;
        Application::from_config(config)
    };
    let (release, rx) = mpsc::channel();
    let owner = open(rx)?;
    let reader = open(mpsc::channel().1)?;
    let turn = event("stop-inference", "web", json!("hello"));
    std::thread::scope(|scope| -> Result<()> {
        let task = scope.spawn(|| owner.dispatch_stream(turn.clone(), &caller(), None, None));
        wait.recv_timeout(Duration::from_secs(10)).unwrap();
        let id = reader.delivery_run(&turn, &caller())?.unwrap().id;
        let stop = reader.cancel_run(&id, &caller());
        release.send(()).unwrap();
        assert_eq!(stop?.status, RunStatus::Cancelled);
        let result = task.join().unwrap()?;
        assert_eq!(result.run.status, RunStatus::Cancelled);
        assert!(
            reader
                .observe_output(&id, &caller(), None)?
                .frames
                .is_empty()
        );
        assert!(
            reader
                .conversation(
                    &caller(),
                    result.run.context.conversation.as_deref().unwrap()
                )?
                .messages
                .is_empty()
        );
        Ok(())
    })?;
    drop((owner, reader));
    std::fs::remove_file(path).unwrap();
    Ok(())
}
