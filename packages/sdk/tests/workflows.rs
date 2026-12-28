use agent360_sdk::{
    MemoryRunStore, Result, SqliteStore, StateStore, VerifiedCaller, unix_time_ms, workflows::*,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn caller() -> VerifiedCaller {
    VerifiedCaller::new("owner").unwrap()
}
fn def(id: &str, input: &str, output: &str, steps: Value) -> Definition {
    serde_json::from_value(json!({"id":id,"version":"v1","input":{"type":input},"output":{"type":output},"steps":steps})).unwrap()
}
fn request(id: &str, workflow: &str, input: Value) -> Start {
    Start {
        id: id.into(),
        workflow: workflow.into(),
        input,
        state: json!({}),
        deadline_ms: unix_time_ms() + 120000,
        runner: "native".into(),
    }
}
fn service(store: Arc<dyn StateStore>) -> Engine {
    Engine::new(store, "sample", "v1", |who, p, _| {
        who == "owner" || who == "reader" && p == Permission::ReadDefinition
    })
    .unwrap()
}
fn db_path() -> std::path::PathBuf {
    std::env::temp_dir().join(agent360_core::telemetry::TraceContext::fresh().trace_id)
}
fn questions(
    store: Arc<dyn StateStore>,
    reopen: impl FnOnce() -> Arc<dyn StateStore>,
) -> Result<()> {
    let app = service(store);
    let who = caller();
    let child = def(
        "review",
        "string",
        "boolean",
        json!([{"id":"confirm","op":{"kind":"ask","prompt":{"title":"Approve?"},"answer":{"type":"boolean"}}}]),
    );
    let parent = def(
        "batch",
        "array",
        "array",
        json!([{"id":"items","op":{"kind":"each","concurrency":2,"limit":4,"body":[{"id":"nested","op":{"kind":"child","workflow":"review"}}]}}]),
    );
    app.publish(&who, vec![parent, child.clone()])?;
    let initial = app.start(
        &who,
        request("r", "batch", json!(["duplicate", "duplicate"])),
    )?;
    assert_eq!(initial.status, Status::Suspended);
    assert_eq!(initial.questions.len(), 2);
    let mut replacement = child;
    replacement.version = "v2".into();
    replacement.steps[0].id = "different".into();
    app.publish(&who, vec![replacement])?;
    drop(app);
    let reopened = reopen();
    let app = service(reopened.clone());
    let page = app.observe(&who, "r", 0)?;
    let path = "root/items/1/nested/confirm";
    let answer = Answer {
        path: path.into(),
        revision: page.snapshot.questions[path].revision,
        value: json!(true),
    };
    assert_eq!(page.snapshot.questions[path].prompt["title"], "Approve?");
    assert!(
        app.answer(&VerifiedCaller::new("reader")?, "r", answer.clone())
            .is_err()
    );
    assert!(
        app.answer(
            &who,
            "r",
            Answer {
                value: json!("bad"),
                ..answer.clone()
            }
        )
        .is_err()
    );
    let one = app.answer(&who, "r", answer.clone())?;
    assert_eq!(one.questions.len(), 1);
    assert!(app.answer(&who, "r", answer).is_err());
    let (path, q) = one.questions.iter().next().unwrap();
    let done = app.answer(
        &who,
        "r",
        Answer {
            path: path.clone(),
            revision: q.revision,
            value: json!(false),
        },
    )?;
    assert_eq!(done.output, Some(json!([false, true])));
    assert_eq!(
        app.observe(&who, "r", page.cursor)?.snapshot.output,
        done.output
    );
    assert_eq!(app.drive(&who, "r")?.revision, done.revision);
    let scope = "workflows-v1:sample";
    let mut raw = reopened.load(scope, "run:r")?.unwrap();
    assert_eq!(raw.value["owner"], "owner");
    assert_eq!(raw.value["records"][path]["answers"], json!([false]));
    raw.value["format"] = json!(99);
    reopened.compare_exchange(scope, "run:r", Some(raw.revision), raw.value)?;
    assert!(app.drive(&who, "r").is_err());
    let updated = app.start(&who, request("new", "batch", json!(["duplicate"])))?;
    assert!(
        updated
            .questions
            .contains_key("root/items/0/nested/different")
    );
    Ok(())
}
#[test]
fn indexed_waits_are_pinned_and_isolated() -> Result<()> {
    let memory = Arc::new(MemoryRunStore::default());
    questions(memory.clone(), || memory)?;
    let path = db_path();
    questions(Arc::new(SqliteStore::open(&path)?), || {
        Arc::new(SqliteStore::open(&path).unwrap())
    })
}

#[test]
fn state_is_projected_and_validated_across_questions() -> Result<()> {
    let mut engine = service(Arc::new(MemoryRunStore::default()));
    engine.bind(
        "score",
        Binding::new(
            "v1",
            json!({"type":"string"}),
            json!({"type":"integer"}),
            true,
            |_, ctx| {
                assert!(ctx.state().get("private").is_none());
                assert!(ctx.update_state(json!({"private":3})).is_err());
                assert!(ctx.set_state(json!({})).is_err());
                if ctx.answers.is_empty() {
                    ctx.set_state(json!({"score":1}))?;
                    ctx.update_state(json!({"score":2}))?;
                    assert_eq!(ctx.state()["score"], 2);
                    Ok(Outcome::Question {
                        prompt: json!({"reason":"confirm"}),
                        schema: json!({"type":"boolean"}),
                    })
                } else {
                    assert_eq!(ctx.state()["score"], 2);
                    Ok(Outcome::Complete(json!(2)))
                }
            },
        ),
    )?;
    let mut d = def(
        "test",
        "string",
        "integer",
        json!([{"id":"score","read":["score"],"write":["score"],"op":{"kind":"call","binding":"score"}}]),
    );
    d.state = json!({"type":"object","properties":{"score":{"type":"integer"},"private":{"type":"string"}},"additionalProperties":false,"required":["score","private"]});
    let who = caller();
    engine.publish(&who, vec![d])?;
    assert!(
        engine
            .start(&who, request("bad", "test", json!("a")))
            .is_err()
    );
    let mut start = request("valid", "test", json!("a"));
    start.state = json!({"score":0,"private":"retained"});
    let paused = engine.start(&who, start)?;
    assert_eq!(paused.state["score"], 2);
    let done = engine.answer(
        &who,
        "valid",
        Answer {
            path: "root/score".into(),
            revision: 1,
            value: json!(true),
        },
    )?;
    assert_eq!(done.status, Status::Succeeded);
    assert_eq!(done.state["private"], "retained");
    Ok(())
}
#[test]
fn selected_paths_retry_once_and_fork_without_mutation() -> Result<()> {
    let count = Arc::new(AtomicUsize::new(0));
    let spy = count.clone();
    let mut e = service(Arc::new(MemoryRunStore::default()));
    e.bind(
        "double",
        Binding::new(
            "1",
            json!({"type":"integer"}),
            json!({"type":"integer"}),
            true,
            move |v, c| {
                spy.fetch_add(1, Ordering::SeqCst);
                if c.attempt == 1 {
                    Ok(Outcome::Retry)
                } else {
                    Ok(Outcome::Complete(json!(v.as_i64().unwrap() * 2)))
                }
            },
        ),
    )?;
    let step = json!({"id":"compute","retry":{"retries":1,"delay_ms":0},"op":{"kind":"call","binding":"double"}});
    let mut options = vec![];
    for id in ["a", "b"] {
        options.push(json!({"id":id,"pointer":"","equals":3,"steps":[step]}));
    }
    let d = def(
        "match",
        "integer",
        "object",
        json!([{"id":"both","op":{"kind":"branch","paths":options}}]),
    );
    let who = caller();
    e.publish(&who, vec![d])?;
    assert_eq!(
        e.start(&who, request("none", "match", json!(4)))?.output,
        Some(json!({}))
    );
    let wait = e.start(&who, request("two", "match", json!(3)))?;
    assert_eq!(wait.status, Status::Waiting);
    let done = e.drive(&who, "two")?;
    assert_eq!(done.output, Some(json!({"a":6,"b":6})));
    assert_eq!(count.load(Ordering::SeqCst), 4);
    let fork = Replay {
        prior_outputs: Default::default(),
        id: "fork".into(),
        revision: done.revision,
        path: "root/both/a/compute".into(),
        input: json!(5),
        state: None,
    };
    e.replay(&who, "two", fork.clone())?;
    assert!(e.replay(&who, "two", fork).is_err());
    assert_eq!(e.drive(&who, "fork")?.output, Some(json!({"a":10,"b":6})));
    assert_eq!(e.inspect(&who, "two")?.revision, done.revision);
    Ok(())
}
#[test]
fn no_effect_redelivery_and_invalid_catalog_is_atomic() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    let count = Arc::new(AtomicUsize::new(0));
    let spy = count.clone();
    e.bind(
        "send",
        Binding::new(
            "1",
            json!({"type":"object"}),
            json!({"type":"object"}),
            false,
            move |_, _| {
                spy.fetch_add(1, Ordering::SeqCst);
                Ok(Outcome::Retry)
            },
        ),
    )?;
    let a = def(
        "safe",
        "object",
        "object",
        json!([{"id":"send","op":{"kind":"call","binding":"send"}}]),
    );
    let bad = def(
        "bad",
        "object",
        "object",
        json!([{"id":"x","op":{"kind":"child","workflow":"bad"}}]),
    );
    assert!(e.publish(&caller(), vec![a.clone(), bad]).is_err());
    for (key, input) in [("unknown", "object"), ("send", "string")] {
        let invalid = def(
            "invalid",
            input,
            "object",
            json!([{"id":"x","op":{"kind":"call","binding":key}}]),
        );
        assert!(e.publish(&caller(), vec![a.clone(), invalid]).is_err());
    }
    let mut code = serde_json::to_value(&a).unwrap();
    code["steps"][0]["op"]["source"] = json!("untrusted");
    assert!(serde_json::from_value::<Definition>(code).is_err());
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert!(e.definition(&caller(), "safe").is_err());
    e.publish(&caller(), vec![a])?;
    assert_eq!(
        e.start(&caller(), request("run", "safe", json!({})))?
            .status,
        Status::Uncertain
    );
    assert_eq!(e.drive(&caller(), "run")?.status, Status::Uncertain);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    Ok(())
}
#[test]
fn schedule_claims_and_redeployment_are_independent() -> Result<()> {
    use agent360_sdk::triggers::{Missed, Schedule};
    let path = db_path();
    let who = caller();
    let e = service(Arc::new(SqliteStore::open(&path)?));
    e.publish(
        &who,
        vec![def(
            "summary",
            "string",
            "string",
            json!([{"id":"exit","op":{"kind":"exit"}}]),
        )],
    )?;
    let mut once = Agenda {
        id: "once".into(),
        workflow: "summary".into(),
        subject: "owner".into(),
        cadence: Cadence::Once { at_ms: 1 },
        input: json!("a"),
        state: json!({}),
        metadata: json!({}),
        runner: "native".into(),
        timeout_ms: 30000,
    };
    e.install_schedule(&who, once.clone(), 2)?;
    assert!(e.history(&who, "once", 0, 1)?.completed);
    once.cadence = Cadence::Once { at_ms: 100 };
    e.install_schedule(&who, once.clone(), 2)?;
    e.pause_schedule(&who, "once", true)?;
    e.pause_schedule(&who, "once", true)?;
    once.input = json!("updated");
    e.install_schedule(&who, once.clone(), 3)?;
    let mut hourly = once.clone();
    hourly.id = "hourly".into();
    hourly.cadence = Cadence::Cron {
        rule: Schedule {
            timezone: "Test".into(),
            expression: "0 * * * *".into(),
            missed: Missed::CatchUp,
            offsets: [(0, 0), (7200, -3600)].into(),
        },
        end_ms: Some(7200000),
    };
    let serialized = serde_json::to_value(&hourly).unwrap();
    serde_json::from_value::<Agenda>(serialized).expect("cadence round trip");
    let mut skip = hourly.clone();
    skip.id = "skip".into();
    if let Cadence::Cron { rule, .. } = &mut skip.cadence {
        rule.missed = Missed::Skip;
    }
    e.install_schedule(&who, skip, 1)?;
    e.install_schedule(&who, hourly, 1)?;
    drop(e);
    let service2 = service(Arc::new(SqliteStore::open(&path)?));
    let e = service(Arc::new(SqliteStore::open(&path)?));
    assert!(e.tick(&who, "once", 100)?.is_none());
    std::thread::scope(|scope| {
        scope.spawn(|| e.tick(&who, "skip", 7200000));
        scope.spawn(|| service2.tick(&who, "skip", 7200000));
    });
    let skipped = e.history(&who, "skip", 0, 10)?;
    assert_eq!(skipped.history.len(), 1);
    assert_eq!(skipped.history[0].at_ms, 7200000);
    assert_eq!(
        e.start(&who, request("manual", "summary", json!("manual")))?
            .output,
        Some(json!("manual"))
    );
    assert!(
        e.history(&VerifiedCaller::new("other")?, "hourly", 0, 32)
            .is_err()
    );
    let _ = std::thread::scope(|scope| {
        let a = scope.spawn(|| e.tick(&who, "hourly", 3600000));
        let b = scope.spawn(|| service2.tick(&who, "hourly", 3600000));
        (a.join().unwrap(), b.join().unwrap())
    });
    while e.tick(&who, "hourly", 7200000)?.is_some() {}
    let h = e.history(&who, "hourly", 0, 32)?;
    assert!(h.completed);
    assert_eq!(h.history.len(), 2);
    assert!(
        h.history
            .iter()
            .all(|f| f.status == Some(Status::Succeeded))
    );
    e.pause_schedule(&who, "once", false)?;
    let fire = e.tick(&who, "once", 200)?.unwrap();
    assert_eq!(e.inspect(&who, &fire.run)?.output, Some(json!("updated")));
    e.install_schedule(&who, once, 250)?;
    assert!(e.tick(&who, "once", 300)?.is_none());
    e.remove_schedule(&who, "once")?;
    assert!(e.history(&who, "once", 0, 2)?.removed);
    Ok(())
}

#[test]
fn repeated_steps_and_mappings_are_bounded() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    e.bind(
        "increment",
        Binding::new(
            "1",
            json!({"type":"integer"}),
            json!({"type":"integer"}),
            true,
            |v, c| {
                assert_eq!(c.metadata["label"], "increment");
                Ok(Outcome::Complete(json!(v.as_u64().unwrap() + 1)))
            },
        ),
    )?;
    let repeat = |id: &str, until: bool, n: u64| {
        def(
            id,
            "integer",
            "object",
            json!([
            {"id":"loop","op":{"kind":"repeat","body":[{"id":"i","metadata":{"label":"increment"},"op":{"kind":"call","binding":"increment"}}],"pointer":"","equals":n,"limit":4,"until":until}},
            {"id":"result","op":{"kind":"map","fields":{"original":"/input","processed":"/steps/loop"}}}
            ]),
        )
    };
    e.publish(
        &caller(),
        vec![
            repeat("until", true, 3),
            repeat("while", false, 1),
            repeat("exhaust", true, 10),
        ],
    )?;
    for (name, expected) in [("until", 3), ("while", 2)] {
        let result = e.start(&caller(), request(name, name, json!(0)))?;
        assert_eq!(
            result.output,
            Some(json!({"original":0,"processed":expected}))
        );
    }
    assert_eq!(
        e.start(&caller(), request("limit", "exhaust", json!(0)))?
            .status,
        Status::Failed
    );
    Ok(())
}

struct Worker(bool);
impl Runner for Worker {
    fn version(&self) -> &str {
        "v1"
    }
    fn supports(&self, capability: &str) -> bool {
        self.0 || capability != "wait"
    }
    fn execute(
        &self,
        _: &str,
        _: &str,
        _: u64,
        task: &mut dyn FnMut() -> Result<Outcome>,
    ) -> Result<Outcome> {
        task()
    }
}
#[test]
fn timers_runner_limits_and_callback_errors() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    e.runner("remote", Arc::new(Worker(true)))?;
    e.runner("incomplete", Arc::new(Worker(false)))?;
    e.bind(
        "reject",
        Binding::new(
            "1",
            json!({"type":"string"}),
            json!({"type":"string"}),
            true,
            |_, _| Ok(Outcome::Retry),
        ),
    )?;
    let mut flow = def(
        "delay",
        "string",
        "string",
        json!([
        {"id":"sleep","op":{"kind":"sleep","delay_ms":20}},
        {"id":"fail","retry":{"retries":0,"delay_ms":0},"op":{"kind":"call","binding":"reject"}}
        ]),
    );
    flow.retry.retries = 3;
    e.publish(&caller(), vec![flow])?;
    e.on_event(|_, _, _| Err(agent360_sdk::Error("observer failed".into())));
    let mut req = request("bad", "delay", json!("x"));
    req.runner = "incomplete".into();
    assert!(e.start(&caller(), req).is_err());
    assert!(e.inspect(&caller(), "bad").is_err());
    for runner in ["native", "remote"] {
        let mut req = request(runner, "delay", json!("x"));
        req.runner = runner.into();
        let waiting = e.start(&caller(), req)?;
        assert_eq!(waiting.status, Status::Waiting);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let final_run = e.drive(&caller(), runner)?;
        assert_eq!(final_run.status, Status::Failed);
        assert_eq!(final_run.attempts["root/fail"], 1);
        assert_eq!(e.drive(&caller(), runner)?.revision, final_run.revision);
    }
    Ok(())
}

#[test]
fn race_answers_and_revoke_open_read() -> Result<()> {
    use std::sync::atomic::AtomicBool;
    let visible = Arc::new(AtomicBool::new(true));
    let grant = visible.clone();
    let e = Engine::new(
        Arc::new(MemoryRunStore::default()),
        "sample",
        "v1",
        move |_, p, _| p != Permission::ReadStep || grant.load(Ordering::SeqCst),
    )?;
    let who = caller();
    e.publish(
        &who,
        vec![def(
            "wait",
            "integer",
            "integer",
            json!([{"id":"q","op":{"kind":"ask","prompt":"Value","answer":{"type":"integer"}}}]),
        )],
    )?;
    let initial = e.start(&who, request("one", "wait", json!(0)))?;
    let a = Answer {
        path: "root/q".into(),
        revision: initial.questions["root/q"].revision,
        value: json!(3),
    };
    let results = std::thread::scope(|s| {
        let f = || e.answer(&who, "one", a.clone()).is_ok();
        let t = s.spawn(f);
        let u = s.spawn(f);
        [t.join().unwrap(), u.join().unwrap()]
    });
    assert_eq!(results.into_iter().filter(|ok| *ok).count(), 1);
    let page = e.observe(&who, "one", 0)?;
    let pending = e.start(&who, request("revoked", "wait", json!(0)))?;
    let e = Arc::new(e);
    let sub = e.subscribe(&who, "revoked")?;

    visible.store(false, Ordering::SeqCst);
    assert!(sub.page(0).is_err());
    assert!(e.answer(&who, "revoked", a).is_err());
    visible.store(true, Ordering::SeqCst);
    assert_eq!(e.inspect(&who, "revoked")?.revision, pending.revision);
    visible.store(false, Ordering::SeqCst);
    assert!(e.observe(&who, "one", page.cursor).is_err());
    assert!(e.inspect(&who, "one").is_err());
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn postgres_reopen_workflow() -> Result<()> {
    let url = std::env::var("AGENT360_TEST_POSTGRES").unwrap();
    let open = || {
        Arc::new(agent360_sdk::PostgresStore::connect_local(&url).unwrap()) as Arc<dyn StateStore>
    };
    questions(open(), open)?;
    parallel_projection(open(), open)
}
#[test]
fn native_agent_tool_pipeline_survives_review() -> Result<()> {
    use agent360_sdk::{
        Application, Callable, Effect, Graph, LaunchStore, Model, ModelProvider, ModelRequest,
        ModelResponse, ModelResult, ProjectAgent, ProjectSource, RunStore, WorkflowBuilder,
        inferred_tool, project,
    };
    const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "workflow test");
    const PROMPT: ProjectSource =
        ProjectSource::new("src/agent360_src/agents/prompts/assistant.md", "Echo");
    struct Local;
    impl ModelProvider for Local {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            Ok(ModelResponse::text(
                &r.model,
                r.messages.last().unwrap().text_content(),
            ))
        }
    }
    fn pipeline() -> Result<Graph> {
        WorkflowBuilder::new("pipeline")
            .then(Callable::<String, String>::agent("assistant").as_step("ask", Effect::Reconcile))
            .then(
                Callable::<String, String>::tool("format")
                    .map(|s: String| Ok(s.to_uppercase()), Ok)
                    .as_step("format", Effect::Pure),
            )
            .build()
    }
    for sqlite in [false, true] {
        let project = project! {"example",SRC;
        model("echo",Model::new(Local,"fixture/text"),SRC);
        tool(inferred_tool("format","format",|v:String|Ok(format!("result:{v}"))),SRC);
        agent(ProjectAgent::new("assistant",SRC,PROMPT,"echo"));
        workflow(pipeline()?,SRC);
        }
        .build()?;
        let path = db_path();
        let make = || -> Result<Engine> {
            fn connect<S: RunStore + StateStore + 'static>(
                store: Arc<S>,
            ) -> (LaunchStore, Arc<dyn StateStore>) {
                (store.clone(), store)
            }
            let (store, db) = if sqlite {
                connect(Arc::new(SqliteStore::open(&path)?))
            } else {
                connect(Arc::new(MemoryRunStore::default()))
            };
            let app = Arc::new(Application::from_config(project.launch_config(store)?)?);
            let mut e = service(db);
            e.bind(
                "pipeline",
                Binding::graph(
                    app,
                    "pipeline",
                    json!({"type":"string"}),
                    json!({"type":"string"}),
                )?,
            )?;
            Ok(e)
        };
        let mut engine = make()?;
        let paths=["first","second"].into_iter().map(|id|json!({"id":id,"pointer":"","equals":"yes","steps":[{"id":"native","op":{"kind":"call","binding":"pipeline"}}]})).collect::<Vec<_>>();
        let d = def(
            "outer",
            "string",
            "object",
            json!([{"id":"review","op":{"kind":"ask","prompt":"Input?","answer":{"type":"string"}}},{"id":"join","op":{"kind":"branch","paths":paths}}]),
        );
        engine.publish(&caller(), vec![d])?;
        let paused = engine.start(&caller(), request("native", "outer", json!("begin")))?;
        if sqlite {
            drop(engine);
            engine = make()?;
        }
        let result = engine.answer(
            &caller(),
            "native",
            Answer {
                path: "root/review".into(),
                revision: paused.questions["root/review"].revision,
                value: json!("yes"),
            },
        )?;
        assert_eq!(result.status, Status::Succeeded);
        let value = result.output.unwrap();
        assert_eq!(value["first"], value["second"]);
        assert_eq!(value["first"], "result:YES");
    }
    Ok(())
}

#[test]
fn outcomes_are_consistent_and_progress_is_ephemeral() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    e.bind(
        "route",
        Binding::new(
            "v1",
            json!({"type":"string"}),
            json!({"type":"string"}),
            true,
            |v, c| {
                c.progress(json!("working"))?;
                Ok(match v.as_str().unwrap() {
                    "deny" => Outcome::PolicyStop,
                    "fail" => Outcome::Fail,
                    "retry" => Outcome::Retry,
                    _ => Outcome::Exit(v),
                })
            },
        ),
    )?;
    let mut d = def(
        "route",
        "string",
        "string",
        json!([{"id":"ask","op":{"kind":"ask","prompt":"?","answer":{"type":"string"}}},{"id":"call","op":{"kind":"call","binding":"route"}}]),
    );
    let mut fallback = d.clone();
    fallback.id = "fallback".into();
    fallback.steps[1].on_failure = Some(json!("fallback"));
    d.retry = Retry {
        retries: 1,
        delay_ms: 15,
    };
    e.publish(&caller(), vec![d, fallback])?;
    e.on_event(|_, _, _| Err(agent360_sdk::Error("ignored".into())));
    let e = Arc::new(e);
    for (id, expected) in [
        ("deny", Status::PolicyStop),
        ("fail", Status::Failed),
        ("ok", Status::Succeeded),
        ("cancel", Status::Cancelled),
        ("retry", Status::Waiting),
        ("fallback", Status::Succeeded),
    ] {
        let who = caller();
        let wait = e.start(
            &who,
            request(
                id,
                if id == "fallback" {
                    "fallback"
                } else {
                    "route"
                },
                json!("start"),
            ),
        )?;
        let observer = e.subscribe(&who, id)?;
        let page = observer.page(0)?;
        assert_eq!(page.snapshot.revision, wait.revision);
        let result = if id == "cancel" {
            e.cancel(&who, id)?
        } else {
            e.answer(
                &who,
                id,
                Answer {
                    path: "root/ask".into(),
                    revision: 1,
                    value: json!(if id == "fallback" { "fail" } else { id }),
                },
            )?
        };
        assert_eq!(result.status, expected);
        let final_page = observer.page(page.cursor)?;
        assert_eq!(final_page.snapshot.status, expected);
        assert_eq!(result.revision, e.inspect(&who, id)?.revision);
        assert_eq!(final_page.progress.len(), usize::from(id != "cancel"));
        assert!(e.subscribe(&who, id)?.page(0)?.progress.is_empty());
        if id == "fallback" {
            assert_eq!(result.output, Some(json!("fallback")));
            assert!(final_page.events.iter().any(|e| e.kind == "error"));
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    let work = e.recover_due(&caller(), 16)?;
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].1.as_ref().unwrap(), &Status::Failed);
    assert_eq!(e.inspect(&caller(), "retry")?.attempts["root/call"], 2);
    Ok(())
}

fn parallel_projection(
    store: Arc<dyn StateStore>,
    open: impl FnOnce() -> Arc<dyn StateStore>,
) -> Result<()> {
    let mut e = service(store);
    let who = caller();
    e.bind(
        "writer",
        Binding::typed::<String, String>("v1", true, |v, c| {
            assert!(c.state().get("private").is_none());
            assert!(c.update_state(json!({"count":"invalid"})).is_err());
            let n = if c.path.contains("/first/") {
                std::thread::sleep(std::time::Duration::from_millis(25));
                1
            } else {
                2
            };
            c.update_state(json!({"count":n}))?;
            Ok(v)
        })?,
    )?;
    let mut child = def(
        "projection",
        "string",
        "string",
        json!([{"id":"call","read":["count"],"write":["count"],"op":{"kind":"call","binding":"writer"}}]),
    );
    child.state = json!({"type":"object","properties":{"count":{"type":"integer"}},"additionalProperties":false,"required":["count"]});
    let paths=["first","second"].map(|id|json!({"id":id,"always":true,"steps":[{"id":"child","read":["count"],"write":["count"],"op":{"kind":"child","workflow":"projection"}}]}));
    let mut parent = def(
        "join",
        "string",
        "object",
        json!([{"id":"both","op":{"kind":"branch","paths":paths}}]),
    );
    parent.state = json!({"type":"object","properties":{"count":{"type":"integer"},"private":{"type":"string"}},"additionalProperties":false,"required":["count","private"]});
    assert!(
        e.publish(&who, vec![parent.clone(), child.clone()])
            .is_err()
    );
    if let Op::Branch {
        ordered_overwrite, ..
    } = &mut parent.steps[0].op
    {
        ordered_overwrite.insert("count".into());
    }
    e.publish(&who, vec![parent, child])?;
    let mut req = request("joined", "join", json!("input"));
    req.state = json!({"count":0,"private":"retained"});
    let out = e.start(&who, req)?;
    assert_eq!(out.status, Status::Succeeded);
    assert_eq!(out.selections["root/both"], ["first", "second"]);
    drop(e);
    let restored = service(open());
    let saved = restored.inspect(&who, "joined")?;
    assert_eq!(saved.state, json!({"count":2,"private":"retained"}));
    assert_eq!(saved.revision, out.revision);
    Ok(())
}
#[test]
fn nested_projection_and_ordered_writes_survive_reopen() -> Result<()> {
    let memory = Arc::new(MemoryRunStore::default());
    parallel_projection(memory.clone(), || memory)?;
    let path = db_path();
    parallel_projection(Arc::new(SqliteStore::open(&path)?), || {
        Arc::new(SqliteStore::open(&path).unwrap())
    })
}

#[test]
fn history_gap_recovers_without_executing_again() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    e.bind(
        "echo",
        Binding::typed::<String, String>("v1", true, |s, _| Ok(s))?,
    )?;
    let mut flow = def(
        "long",
        "string",
        "array",
        json!([{"id":"list","op":{"kind":"each","concurrency":4,"limit":130,"body":[{"id":"echo","op":{"kind":"call","binding":"echo"}}]}}]),
    );
    flow.input = json!({"type":"array","items":{"type":"string"}});
    flow.max_steps = 140;
    e.publish(&caller(), vec![flow])?;
    let out = e.start(&caller(), request("gap", "long", json!(vec!["x"; 130])))?;
    let page = e.observe(&caller(), "gap", 0)?;
    assert!(page.gap && page.events.is_empty());
    assert_eq!(page.snapshot.output, out.output);
    assert_eq!(page.snapshot.status, Status::Succeeded);
    assert_eq!(
        e.observe(&caller(), "gap", page.cursor)?.snapshot.revision,
        out.revision
    );
    Ok(())
}

#[test]
fn durable_wakeup_and_lost_claim_conformance() -> Result<()> {
    use std::sync::atomic::AtomicU64;
    for runner in ["native", "remote"] {
        let path = db_path();
        let now = Arc::new(AtomicU64::new(1));
        let hits = Arc::new(AtomicUsize::new(0));
        let make = || -> Result<Engine> {
            let mut e = service(Arc::new(SqliteStore::open(&path)?));
            let t = now.clone();
            e.timer_clock(move || t.load(Ordering::SeqCst));
            let calls = hits.clone();
            e.bind(
                "echo",
                Binding::typed::<String, String>("v1", true, move |s, c| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    if s == "late" {
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_secs(3);
                        while calls.load(Ordering::SeqCst) == 2
                            && std::time::Instant::now() < deadline
                        {
                            std::thread::yield_now();
                        }
                    }
                    assert_eq!(c.subject, "owner");
                    Ok(s)
                })?,
            )?;
            e.runner("remote", Arc::new(Worker(true)))?;
            Ok(e)
        };
        let e = make()?;
        let who = caller();
        let flow = def(
            "timer",
            "string",
            "string",
            json!([{"id":"wake","op":{"kind":"sleep_until","at_ms":100}},{"id":"dispatch","op":{"kind":"call","binding":"echo"}}]),
        );
        e.publish(&who, vec![flow])?;
        for id in ["due", "cancel", "expired"] {
            let mut req = request(id, "timer", json!("ok"));
            req.runner = runner.into();
            assert_eq!(e.start(&who, req)?.status, Status::Waiting);
        }
        e.cancel(&who, "cancel")?;
        drop(e);
        let db = SqliteStore::open(&path)?;
        let scope = "workflows-v1:sample";
        let mut row = db.load(scope, "run:expired")?.unwrap();
        row.value["deadline"] = json!(1);
        db.compare_exchange(scope, "run:expired", Some(row.revision), row.value)?;
        let a = make()?;
        let b = make()?;
        assert_eq!(a.recover_due(&who, 16)?.len(), 1);
        assert_eq!(a.inspect(&who, "expired")?.status, Status::Cancelled);
        now.store(100, Ordering::SeqCst);
        std::thread::scope(|s| {
            s.spawn(|| a.recover_due(&who, 16).unwrap());
            s.spawn(|| b.recover_due(&who, 16).unwrap());
        });
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(a.inspect(&who, "due")?.status, Status::Succeeded);
        assert_eq!(a.inspect(&who, "cancel")?.status, Status::Cancelled);
        let mut req = request("late", "timer", json!("late"));
        req.runner = runner.into();
        std::thread::scope(|s| -> Result<()> {
            let pending = s.spawn(|| a.start(&who, req));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while hits.load(Ordering::SeqCst) < 2 && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
            let active = b.inspect(&who, "late")?;
            assert_eq!(active.status, Status::Running);
            assert!(
                b.replay(
                    &who,
                    "late",
                    Replay {
                        prior_outputs: Default::default(),
                        id: "bad".into(),
                        revision: active.revision,
                        path: "root/dispatch".into(),
                        input: json!("x"),
                        state: None
                    }
                )
                .is_err()
            );
            assert!(b.drive(&who, "late").is_err());
            b.cancel(&who, "late")?;
            hits.store(3, Ordering::SeqCst);
            assert!(pending.join().unwrap().is_err());
            assert_eq!(b.inspect(&who, "late")?.status, Status::Cancelled);
            Ok(())
        })?;
        let mut row = db.load(scope, "run:due")?.unwrap();
        row.value["format"] = json!(99);
        db.compare_exchange(scope, "run:due", Some(row.revision), row.value)?;
        assert!(a.inspect(&who, "due").is_err());
    }
    Ok(())
}

#[test]
fn fork_requires_fresh_review_and_cannot_send() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    let count = Arc::new(AtomicUsize::new(0));
    let spy = count.clone();
    e.bind(
        "send",
        Binding::typed::<String, String>("v1", false, move |v, _| {
            spy.fetch_add(1, Ordering::SeqCst);
            Ok(v)
        })?,
    )?;
    let who = caller();
    let d = def(
        "action",
        "string",
        "string",
        json!([{"id":"review","op":{"kind":"ask","prompt":"Approve","answer":{"type":"string"}}},{"id":"send","op":{"kind":"call","binding":"send"}}]),
    );
    e.publish(&who, vec![d])?;
    let answer = Answer {
        path: "root/review".into(),
        revision: 1,
        value: json!("yes"),
    };
    e.start(&who, request("source", "action", json!("yes")))?;
    let done = e.answer(&who, "source", answer.clone())?;
    let fork = Replay {
        prior_outputs: Default::default(),
        id: "fork".into(),
        revision: done.revision,
        path: "root/send".into(),
        input: json!("new"),
        state: None,
    };
    assert!(
        e.replay(
            &who,
            "source",
            Replay {
                input: json!({"bad":true}),
                ..fork.clone()
            }
        )
        .is_err()
    );
    assert!(e.inspect(&who, "fork").is_err());
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| e.replay(&who, "source", fork.clone()).is_ok());
        let b = s.spawn(|| e.replay(&who, "source", fork.clone()).is_ok());
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.into_iter().filter(|v| *v).count(), 1);
    assert_eq!(
        e.observe(&who, "fork", 0)?.snapshot.status,
        Status::Suspended
    );
    assert_eq!(e.answer(&who, "fork", answer)?.status, Status::PolicyStop);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(e.inspect(&who, "source")?.revision, done.revision);
    Ok(())
}

#[test]
fn pinned_wait_refuses_missing_runner_and_expired_reply() -> Result<()> {
    let db = Arc::new(MemoryRunStore::default());
    let mut e = service(db.clone());
    e.runner("remote", Arc::new(Worker(true)))?;
    let flow = def(
        "wait",
        "string",
        "string",
        json!([{"id":"ask","op":{"kind":"ask","prompt":"?","answer":{"type":"string"}}}]),
    );
    e.publish(&caller(), vec![flow])?;
    let mut req = request("pending", "wait", json!("value"));
    req.runner = "remote".into();
    let wait = e.start(&caller(), req)?;
    let reply = Answer {
        path: "root/ask".into(),
        value: json!("yes"),
        revision: 1,
    };
    assert!(
        service(db.clone())
            .answer(&caller(), "pending", reply.clone())
            .is_err()
    );
    assert_eq!(e.inspect(&caller(), "pending")?.revision, wait.revision);
    let scope = "workflows-v1:sample";
    let mut row = db.load(scope, "run:pending")?.unwrap();
    row.value["deadline"] = json!(1);
    db.compare_exchange(scope, "run:pending", Some(row.revision), row.value)?;
    assert!(e.answer(&caller(), "pending", reply).is_err());
    let expired = e.inspect(&caller(), "pending")?;
    assert!(
        e.replay(
            &caller(),
            "pending",
            Replay {
                prior_outputs: Default::default(),
                id: "expired".into(),
                revision: expired.revision,
                path: "root/ask".into(),
                input: json!("value"),
                state: None
            }
        )
        .is_err()
    );
    assert!(e.inspect(&caller(), "expired").is_err());
    assert_eq!(e.drive(&caller(), "pending")?.status, Status::Cancelled);
    Ok(())
}

#[test]
fn nested_lists_missing_predicates_and_replay_admission() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    let who = caller();
    let count = Arc::new(AtomicUsize::new(0));
    let spy = count.clone();
    e.bind(
        "work",
        Binding::typed::<String, String>("v1", true, move |v, _| {
            spy.fetch_add(1, Ordering::SeqCst);
            Ok(v)
        })?,
    )?;
    let each = json!({"id":"inner","op":{"kind":"each","concurrency":2,"limit":3,"body":[{"id":"work","op":{"kind":"call","binding":"work"}}]}});
    let lists = def(
        "lists",
        "array",
        "array",
        json!([{"id":"outer","op":{"kind":"each","concurrency":2,"limit":3,"body":[each]}}]),
    );
    let bad = def(
        "bad",
        "string",
        "object",
        json!([{"id":"branch","op":{"kind":"branch","paths":[{"id":"ok","always":true,"steps":[{"id":"work","op":{"kind":"call","binding":"work"}}]},{"id":"bad","pointer":"/missing","equals":true,"steps":[{"id":"work","op":{"kind":"call","binding":"work"}}]}]}}]),
    );
    e.publish(&who, vec![lists, bad])?;
    assert_eq!(
        e.start(&who, request("predicate", "bad", json!("ok")))?
            .status,
        Status::Failed
    );
    assert_eq!(count.load(Ordering::SeqCst), 0);
    let input = json!([["a", "b"], ["c"]]);
    let out = e.start(&who, request("lists", "lists", input.clone()))?;
    assert_eq!(out.output, Some(input));
    assert_eq!(out.results["root/outer/0/inner/1/work"], "b");
    let fork = Replay {
        prior_outputs: Default::default(),
        id: "revised".into(),
        revision: out.revision,
        path: "root/outer/0/inner/1/work".into(),
        input: json!("new"),
        state: None,
    };
    assert!(
        e.replay(&VerifiedCaller::new("other")?, "lists", fork.clone())
            .is_err()
    );
    let child = e.replay(&who, "lists", fork)?;
    assert_eq!(child.output, Some(json!([["a", "new"], ["c"]])));
    assert_eq!(count.load(Ordering::SeqCst), 4);
    Ok(())
}

#[test]
fn hypothetical_results_are_typed_and_cannot_forge_authority() -> Result<()> {
    let mut e = service(Arc::new(MemoryRunStore::default()));
    let who = caller();
    for (id, pure) in [("echo", true), ("effect", false)] {
        e.bind(
            id,
            Binding::typed::<String, String>("v1", pure, |v, _| Ok(v))?,
        )?;
    }
    let flow = def(
        "simulate",
        "string",
        "object",
        json!([
 {"id":"receipt","op":{"kind":"call","binding":"effect"}},
 {"id":"echo","op":{"kind":"call","binding":"echo"}},
 {"id":"map","op":{"kind":"map","fields":{"value":"/steps/echo"}}}]),
    );
    e.publish(&who, vec![flow])?;
    let source = e.start(&who, request("source", "simulate", json!("a")))?;
    let request = |key: &str, value: Value| Replay {
        id: "what-if".into(),
        path: "root/map".into(),
        revision: source.revision,
        input: json!("a"),
        state: None,
        prior_outputs: [(key.into(), value)].into(),
    };
    assert!(
        e.replay(&who, "source", request("root/receipt", json!("forged")))
            .is_err()
    );
    assert!(
        e.replay(&who, "source", request("root/echo", json!(1)))
            .is_err()
    );
    let revised = e.replay(&who, "source", request("root/echo", json!("b")))?;
    assert_eq!(revised.output, Some(json!({"value":"b"})));
    assert_eq!(
        e.inspect(&who, "source")?.output,
        Some(json!({"value":"a"}))
    );
    assert!(
        e.observe(&who, "what-if", 0)?
            .events
            .iter()
            .any(|e| e.kind == "overridden")
    );
    Ok(())
}
