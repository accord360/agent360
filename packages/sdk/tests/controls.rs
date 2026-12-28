//! Executable, SDK-only workflow control examples with no network transports.
use agent360_sdk::{controls::*, *};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
fn task(
    id: &str,
    next: Transition,
    f: impl Fn(Value) -> Result<Value> + Send + Sync + 'static,
) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        input: Input::Previous,
        effect: Effect::Pure,
        output: Contract::typed::<Value>(),
        next,
        task: Arc::new(TypedTask::new(f)),
        reviewer: None,
    }
}
fn end(id: &'static str) -> Node {
    task(id, Transition::End, move |_| Ok(json!(id)))
}
fn graph(nodes: impl IntoIterator<Item = Node>) -> Result<Graph> {
    WorkflowBuilder::new("flow").steps(nodes).build()
}
#[test]
fn prebuilt_boundaries_preserve_the_typed_plan_and_step_budget() -> Result<()> {
    let length = || map("length", |value: String| Ok(value.len()));
    let flow = WorkflowBuilder::new("length")
        .max_steps(1)
        .start(builtins::START)
        .then(length())
        .end(builtins::END)?;
    let original = WorkflowBuilder::new("length")
        .max_steps(1)
        .then(length())
        .build()?;
    let boundary = flow.boundaries();
    assert_eq!(boundary.start.name, "START");
    assert_eq!(boundary.end.name, "END");
    assert_eq!(boundary.entry.as_deref(), Some("length"));
    assert_eq!(boundary.exits, ["length"]);
    assert_eq!(flow.nodes.len(), 1);
    assert_eq!(flow.compile()?, original.compile()?);
    assert_eq!(flow.compile()?.boundaries(), Some(boundary));
    for id in [START_ID, END_ID] {
        assert!(builtins::CATALOG.contains(&("step", id)));
    }
    Ok(())
}

#[test]
fn outer_exits_do_not_collide_with_step_names_or_reveal_hidden_targets() -> Result<()> {
    let flow = graph([
        task(
            "choose",
            Transition::Route {
                allowed: vec![START_ID.into(), END_ID.into()],
                select: Arc::new(|_| Ok(Some(END_ID.into()))),
            },
            Ok,
        ),
        end(START_ID),
        end(END_ID),
        end("detached"),
    ])?;
    let bounds = flow.boundaries();
    assert_eq!(bounds.exits, [END_ID, START_ID]);
    assert!(!flow.nodes.contains_key(&bounds.start.id));
    assert!(!flow.nodes.contains_key(&bounds.end.id));
    assert_eq!(flow.compile()?.boundaries(), Some(bounds.clone()));
    let visible = bounds.visible(|id| id == END_ID);
    assert!(visible.entry.is_none());
    assert_eq!(visible.exits, [END_ID]);
    Ok(())
}

fn owner() -> VerifiedCaller {
    VerifiedCaller::new("owner").unwrap()
}
fn ctx() -> Invocation {
    Invocation {
        caller: "owner".into(),
        ..Default::default()
    }
}
fn app(g: Graph) -> Result<Application<'static, Arc<MemoryRunStore>>> {
    let mut cfg = ApplicationConfig::new(Arc::new(MemoryRunStore::default()));
    cfg.workflows.push(("flow".into(), g));
    Application::from_config(cfg)
}
fn run(g: Graph, v: Value) -> Result<GraphRun> {
    app(g)?.run_workflow("flow", "one", v, ctx())
}
fn support() -> Result<Graph> {
    graph([
        conditional(
            "route",
            vec![
                When::new("/urgent", "escalate"),
                When::new("/premium", "priority"),
            ],
            "regular",
        ),
        end("escalate"),
        end("priority"),
        end("regular"),
    ])
}
#[test]
fn support_routing() -> Result<()> {
    for (v, result) in [
        (json!({"urgent":true,"premium":true}), "escalate"),
        (json!({"urgent":true}), "escalate"),
        (json!({"urgent":false,"premium":true}), "priority"),
        (json!({"urgent":false,"premium":false}), "regular"),
    ] {
        let r = run(support()?, v)?;
        assert_eq!(r.output, Some(json!(result)));
        assert_eq!(r.steps.len(), 2);
    }
    assert_eq!(
        run(support()?, json!({"urgent":"true"}))?.status,
        RunStatus::Failed
    );
    assert!(graph([conditional("bad", vec![When::new("/x", "absent")], "bad")]).is_err());
    assert!(graph([conditional("bad", vec![], "bad")]).is_err());
    let mut spoof = end("custom");
    spoof.task = Arc::new(StepDefinition::new(
        "sdk.switch",
        TypedTask::new(|v: Value| Ok(v)),
    ));
    assert!(graph([spoof]).is_err());
    assert!(graph([end("a"), end("a")]).is_err());
    Ok(())
}
#[test]
fn onboarding() -> Result<()> {
    let plan = |cases| {
        graph([
            switch("status", "/status", Scalar::String, cases, "other"),
            end("new"),
            end("renew"),
            end("other"),
        ])
    };
    let valid = || {
        plan(vec![
            Case::new("new", "new"),
            Case::new("existing", "renew"),
        ])
    };
    for (key, expected) in [("new", "new"), ("existing", "renew"), ("New", "other")] {
        assert_eq!(
            run(valid()?, json!({"status":key}))?.output,
            Some(json!(expected))
        );
    }
    for v in [json!({}), json!({"status":2})] {
        assert_eq!(run(valid()?, v)?.status, RunStatus::Failed);
    }
    assert!(plan(vec![Case::new("new", "new"), Case::new("new", "renew")]).is_err());
    assert!(plan(vec![Case::new(1, "new")]).is_err());
    Ok(())
}
fn leads(n: usize) -> Result<Graph> {
    graph([
        iterator("leads", "/leads", "enrich", "done", n, 3),
        task("enrich", Transition::Next("done".into()), |v| {
            if v == 0 {
                return Err(Error("invalid lead".into()));
            }
            if v == 1 {
                std::thread::sleep(std::time::Duration::from_millis(8))
            }
            Ok(v)
        }),
        task("done", Transition::End, Ok),
    ])
}
#[test]
fn enrichment() -> Result<()> {
    for list in [json!([]), json!([1, 2, 2])] {
        let r = run(leads(2)?, json!({"leads":list}))?;
        assert_eq!(r.output, Some(list.clone()));
        assert_eq!(r.steps.len(), 2 + list.as_array().unwrap().len());
    }
    for list in [json!([0, 2]), json!([1, 2, 3, 4]), json!(1)] {
        let r = run(leads(1)?, json!({"leads":list}))?;
        assert_eq!(r.status, RunStatus::Failed);
        assert!(!r.steps.values().any(|s| s.node == "done"));
    }
    assert!(leads(33).is_err());
    assert!(leads(0).is_err());
    Ok(())
}
fn sales(fail: usize, spy: Arc<AtomicUsize>) -> Result<Graph> {
    let count = AtomicUsize::new(0);
    let fork = Transition::Parallel {
        branches: [
            ("a".into(), "pipeline".into()),
            ("b".into(), "renewals".into()),
        ]
        .into(),
        join: "digest".into(),
    };
    let mut deliver = task("deliver", Transition::End, move |v| {
        spy.fetch_add(1, SeqCst);
        Ok(v)
    });
    deliver.effect = Effect::Idempotent;
    graph([
        task("fork", fork, Ok),
        task("pipeline", Transition::Next("digest".into()), move |_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            if count.fetch_add(1, SeqCst) < fail {
                Err(Error("unavailable".into()))
            } else {
                Ok(json!(12))
            }
        }),
        task("renewals", Transition::Next("digest".into()), |_| {
            Ok(json!(3))
        }),
        collect_with_retries("digest", Transition::Next("deliver".into()), 1),
        deliver,
    ])
}
#[test]
fn sales_digest() -> Result<()> {
    let spy = Arc::new(AtomicUsize::new(0));
    let a = app(sales(2, spy.clone())?)?;
    let r = a.run_workflow("flow", "failure", json!({}), ctx())?;
    assert_eq!(r.status, RunStatus::Failed);
    assert!(r.output.is_none());
    assert_eq!(r.steps.len(), 3);
    assert_eq!(
        r.steps
            .values()
            .find(|s| s.node == "pipeline")
            .unwrap()
            .attempts,
        2
    );
    assert!(a.resume_workflow("failure").is_err() || spy.load(SeqCst) == 0);
    assert_eq!(spy.load(SeqCst), 0);
    let r = run(sales(1, spy.clone())?, json!({}))?;
    assert_eq!(r.output, Some(json!({"pipeline":12,"renewals":3})));
    assert_eq!(spy.load(SeqCst), 1);
    let mut g = sales(0, spy.clone())?;
    g.nodes
        .insert("digest".into(), task("digest", Transition::End, Ok));
    assert_eq!(run(g, json!(null))?.output, Some(json!({"a":12,"b":3})));
    let mut g = sales(0, spy)?;
    if let Transition::Parallel { branches, .. } = &mut g.nodes.get_mut("fork").unwrap().next {
        branches.insert("b".into(), "pipeline".into());
    }
    assert!(g.validate().is_err());
    assert!(graph([collect("digest", Transition::End)]).is_err());
    Ok(())
}
#[test]
fn pending_and_cancellation() -> Result<()> {
    let spy = Arc::new(AtomicUsize::new(0));
    let mut g = sales(0, spy.clone())?;
    g.nodes.get_mut("pipeline").unwrap().reviewer = Some("review".into());
    let a = app(g)?;
    let r = a.run_workflow("flow", "pending", json!({}), ctx())?;
    assert_eq!(r.status, RunStatus::WaitingForApproval);
    assert_eq!(spy.load(SeqCst), 0);
    let path = r
        .steps
        .iter()
        .find(|(_, s)| s.node == "pipeline")
        .unwrap()
        .0;
    assert!(a.decide("pending", path, &owner(), true).is_err());
    a.decide("pending", path, &VerifiedCaller::new("review")?, true)?;
    let done = a.resume_workflow("pending")?;
    assert_eq!(done.status, RunStatus::Succeeded);
    assert_eq!(
        done.steps
            .values()
            .find(|s| s.node == "renewals")
            .unwrap()
            .attempts,
        1
    );
    a.run_workflow("flow", "stop", json!({}), ctx())?;
    a.cancel_run("stop", &owner())?;
    let _ = a.resume_workflow("stop");
    assert_eq!(
        a.inspect_run("stop", &owner())?.status,
        RunStatus::Cancelled
    );
    let timed = a.run_workflow(
        "flow",
        "late",
        json!({}),
        Invocation {
            deadline_unix_ms: Some(1),
            ..ctx()
        },
    );
    assert!(timed.is_err() || timed?.status == RunStatus::Cancelled);
    assert_eq!(spy.load(SeqCst), 1);
    Ok(())
}
#[test]
fn durable_choices_and_item_checkpoints() -> Result<()> {
    for mut old in [support()?, leads(2)?, sales(0, Arc::default())?] {
        let (review, input) = match old.start.as_str() {
            "route" => ("escalate", json!({"urgent":true})),
            "leads" => ("done", json!({"leads":[1,2,2]})),
            _ => ("pipeline", json!({})),
        };
        old.nodes.get_mut(review).unwrap().reviewer = Some("review".into());
        let path = std::env::temp_dir().join(format!(
            "agent360-control-{}-{}-{}.db",
            std::process::id(),
            old.start,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let open = || SqliteStore::open(&path).map(Arc::new);
        let mut cfg = ApplicationConfig::new(open()?);
        cfg.runtime.release = "old".into();
        cfg.workflows.push(("flow".into(), old.clone()));
        let pending =
            Application::from_config(cfg)?.run_workflow("flow", "paused", input, ctx())?;
        assert_eq!(pending.status, RunStatus::WaitingForApproval);
        let mut cfg = ApplicationConfig::new(open()?);
        cfg.runtime.release = "new".into();
        cfg.recovery.push(("old".into(), old));
        cfg.workflows
            .push(("flow".into(), graph([end("changed")])?));
        let a = Application::from_config(cfg)?;
        let key = pending
            .steps
            .iter()
            .find(|(_, s)| s.node == review)
            .unwrap()
            .0;
        assert!(
            a.studio_trace(&VerifiedCaller::new("other")?, "paused")
                .is_err()
        );
        assert!(a.decide("paused", key, &owner(), true).is_err());
        a.decide("paused", key, &VerifiedCaller::new("review")?, true)?;
        let r = a.resume_workflow("paused")?;
        assert_eq!(r.status, RunStatus::Succeeded);
        assert_eq!(r.release, "old");
        assert!(
            r.steps
                .values()
                .all(|s| s.attempts == 1 && s.node != "changed")
        );
        let trace = a.studio_trace(&owner(), "paused")?.1;
        assert_eq!(trace["controls"].as_array().unwrap().len(), 1);
        if review == "escalate" {
            assert_eq!(trace["controls"][0]["edge"], "If");
            assert_eq!(r.output, Some(json!("escalate")));
        }
        if review == "done" {
            assert_eq!(trace["controls"][0]["completed"], 3);
            assert_eq!(r.output, Some(json!([1, 2, 2])));
        }
        drop(a);
        std::fs::remove_file(path).unwrap();
    }
    Ok(())
}
#[test]
#[ignore = "requires AGENT360_TEST_POSTGRES pointing to a disposable test database"]
fn publish_and_reopen_placement() -> Result<()> {
    let application = format!(
        "controls-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let open = || {
        let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
        let mut cfg = ApplicationConfig::new(Arc::new(db));
        cfg.runtime.application = application.clone();
        let mut other = support()?;
        other.id = "other".into();
        cfg.workflows
            .extend([("flow".into(), support()?), ("other".into(), other)]);
        Application::from_config(cfg)
    };
    let a = open()?;
    let before = a.snapshot(None)?;
    let key = r#"step/["flow","route"]"#;
    let mut config = before.components[key].config.clone();
    config["control"]["branches"][0]["target"] = json!("unknown");
    assert!(a.validate_edit(before.generation, key, &config).is_err());
    config["control"]["branches"][0]["target"] = json!("regular");
    let d = a.save_edit(&owner(), before.generation, key.into(), config.clone())?;
    a.preview_edit(&d)?;
    let after = a.publish_edit(&owner(), &d.id)?;
    assert!(after.generation > before.generation);
    drop(a);
    let a = open()?;
    assert_eq!(a.snapshot(None)?.components[key].config, config);
    for (flow, result) in [("flow", "regular"), ("other", "escalate")] {
        let r = a.run_workflow(flow, flow, json!({"urgent":true}), ctx())?;
        assert_eq!(r.output, Some(json!(result)));
        assert_eq!(r.context.config_generation, Some(after.generation));
    }
    Ok(())
}

#[test]
fn ambiguous_and_bypassed_barriers_are_rejected() -> Result<()> {
    let mut g = sales(0, Arc::default())?;
    let mut other = g.nodes["fork"].clone();
    other.id = "another".into();
    g.nodes.insert(other.id.clone(), other);
    assert!(g.validate().is_err());
    g.nodes.remove("another");
    g.start = "choose".into();
    g.nodes.insert(
        "choose".into(),
        conditional("choose", vec![When::new("/bypass", "pipeline")], "fork"),
    );
    assert!(g.validate().is_err());
    Ok(())
}

#[test]
fn required_branch_diagnostics_omit_inputs_and_errors() -> Result<()> {
    let a = app(sales(3, Arc::default())?)?;
    a.run_workflow("flow", "failed", json!({"secret":"sensitive"}), ctx())?;
    let report = a.studio_trace(&owner(), "failed")?.1;
    let branch = &report["controls"][0]["branches"][0];
    assert_eq!(branch["id"], "pipeline");
    assert_eq!(branch["status"], "failed");
    assert_eq!(branch["attempts"], 2);
    assert!(!report.to_string().contains("sensitive"));
    assert!(!report.to_string().contains("unavailable"));
    Ok(())
}

#[test]
fn ordered_else_if_and_configured_bounds() -> Result<()> {
    let plan = graph([
        conditional(
            "route",
            vec![
                When::new("/first", "a"),
                When::new("/second", "b"),
                When::new("/later", "a"),
            ],
            "a",
        ),
        end("a"),
        end("b"),
    ])?;
    let run = run(plan, json!({"first":false,"second":true}))?;
    assert_eq!(run.output, Some(json!("b")));
    assert!(
        run.steps
            .values()
            .any(|s| matches!(&s.decision,Some(Decision::Chosen{label,..}) if label=="Else If 1"))
    );
    let mut g = leads(2)?;
    let original = control(&g.nodes["leads"]).unwrap().clone();
    let mut config = json!(original);
    config["concurrency"] = json!(3);
    assert!(apply_control(&mut g, "leads", config).is_err());
    assert_eq!(control(&g.nodes["leads"]), Some(&original));
    Ok(())
}
