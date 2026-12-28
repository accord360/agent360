use agent360_core::{
    ComponentCall, Contract, Error, GraphTask, Invocation, Result, RunStatus, StateStore, StepHost,
    TypedTask, telemetry,
};
use agent360_runtime::graph::*;
use agent360_storage::{MemoryRunStore, SqliteStore};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
struct Host;
impl StepHost for Host {
    fn call(
        &self,
        _: &ComponentCall,
        _: Value,
        _: &Invocation,
    ) -> Result<agent360_core::TaskOutcome> {
        Err(Error("unexpected component call".into()))
    }
}
fn node(id: &str, task: impl GraphTask + 'static, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(task),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Pure,
        reviewer: None,
    }
}
fn graph(nodes: Vec<Node>) -> Graph {
    Graph {
        id: "test".into(),
        version: "1".into(),
        start: nodes[0].id.clone(),
        nodes: nodes.into_iter().map(|n| (n.id.clone(), n)).collect(),
        input: Contract::typed::<Value>(),
        output: Contract::typed::<Value>(),
        max_steps: 32,
    }
}
fn context() -> Invocation {
    Invocation {
        application: "test-app".into(),
        caller: "verified-person".into(),
        ..Invocation::default()
    }
}
#[test]
fn parallel_join_is_named_and_completed_outputs_are_not_replayed() {
    let barrier = Arc::new(Barrier::new(2));
    let calls = Arc::new(AtomicUsize::new(0));
    let branch = |name: &'static str, delay: u64| {
        let barrier = barrier.clone();
        let calls = calls.clone();
        node(
            name,
            TypedTask::new(move |_: Value| {
                barrier.wait();
                std::thread::sleep(std::time::Duration::from_millis(delay));
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(name.to_owned())
            }),
            Transition::Next("join".into()),
        )
    };
    let g = graph(vec![
        node(
            "fork",
            TypedTask::new(|v: Value| Ok(v)),
            Transition::Parallel {
                branches: BTreeMap::from([
                    ("left".into(), "slow".into()),
                    ("right".into(), "fast".into()),
                ]),
                join: "join".into(),
            },
        ),
        branch("slow", 20),
        branch("fast", 1),
        node(
            "join",
            TypedTask::new(|v: BTreeMap<String, String>| {
                Ok(format!("{}:{}", v["left"], v["right"]))
            }),
            Transition::End,
        ),
    ]);
    let store = MemoryRunStore::default();
    let first = run_graph(
        &g,
        &store,
        &Host,
        "release-1",
        "parallel",
        json!(null),
        context(),
    )
    .unwrap();
    assert_eq!(first.status, RunStatus::Succeeded);
    assert_eq!(first.output, Some(json!("slow:fast")));
    assert_eq!(g.boundaries().exits, ["join"]);
    let flow = first.execution_flow();
    assert_eq!(flow["graph"]["boundaries"]["entry"], "fork");
    assert_eq!(flow["graph"]["boundaries"]["exits"], json!(["join"]));
    assert_eq!(flow["exit"], "join");
    for change in 0..3 {
        let mut incompatible = g.clone();
        match change {
            0 => incompatible.output = Contract::typed::<u64>(),
            1 => incompatible.nodes.get_mut("fast").unwrap().version = "2".into(),
            _ => incompatible.nodes.get_mut("fork").unwrap().next = Transition::Next("join".into()),
        }
        assert!(
            run_graph(
                &incompatible,
                &store,
                &Host,
                "release-1",
                "parallel",
                json!(null),
                context()
            )
            .is_err()
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    run_graph(
        &g,
        &store,
        &Host,
        "release-1",
        "parallel",
        json!(null),
        context(),
    )
    .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(
        run_graph(
            &g,
            &store,
            &Host,
            "release-2",
            "parallel",
            json!(null),
            context()
        )
        .is_err()
    );
}
#[test]
fn explicit_loop_contracts_and_limits_are_enforced() {
    let mut n = node(
        "increment",
        TypedTask::new(|v: u64| Ok(v + 1)),
        Transition::Route {
            allowed: vec!["increment".into()],
            select: Arc::new(|v| Ok((v.as_u64().unwrap() < 3).then(|| "increment".into()))),
        },
    );
    n.output = Contract::typed::<u64>();
    let mut g = graph(vec![n]);
    g.input = Contract::typed::<u64>();
    let store = MemoryRunStore::default();
    let result = run_graph(&g, &store, &Host, "r", "loop", json!(0), context()).unwrap();
    assert_eq!(result.output, Some(json!(3)));
    assert_eq!(result.steps.len(), 3);
    assert!(run_graph(&g, &store, &Host, "r", "invalid", json!("bad"), context()).is_err());
    g.max_steps = 2;
    let failed = run_graph(&g, &store, &Host, "r", "limited", json!(0), context()).unwrap();
    assert_eq!(failed.status, RunStatus::Failed);
}
#[derive(Default)]
struct Signals(Mutex<Vec<telemetry::Signal>>);
impl telemetry::TelemetrySink for Signals {
    fn record(&self, s: telemetry::Signal) {
        self.0.lock().unwrap().push(s)
    }
}
#[test]
fn approval_reopens_sqlite_and_trace_continues_without_replaying_steps() {
    let sink = Arc::new(Signals::default());
    assert!(telemetry::install(sink.clone()).is_ok());
    let calls = Arc::new(AtomicUsize::new(0));
    let effects = Arc::new(AtomicUsize::new(0));
    let prepare = {
        let calls = calls.clone();
        node(
            "prepare",
            TypedTask::new(move |v: Value| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(v)
            }),
            Transition::Next("effect".into()),
        )
    };
    let mut effect = {
        let effects = effects.clone();
        node(
            "effect",
            TypedTask::new(move |v: Value| {
                effects.fetch_add(1, Ordering::SeqCst);
                Ok(v)
            }),
            Transition::End,
        )
    };
    effect.effect = Effect::Reconcile;
    effect.reviewer = Some("reviewer-verified".into());
    let g = graph(vec![prepare, effect]);
    let path = std::env::temp_dir().join(format!(
        "agent360-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    let paused = {
        let store = SqliteStore::open(&path).unwrap();
        run_graph(
            &g,
            &store,
            &Host,
            "stable-release",
            "approval",
            json!({"action":"simulated-only"}),
            context(),
        )
        .unwrap()
    };
    assert_eq!(paused.status, RunStatus::WaitingForApproval);
    assert!(paused.started_ms.is_some());
    assert!(paused.ended_ms.is_none());
    assert_eq!(effects.load(Ordering::SeqCst), 0);
    let approval_step = paused
        .steps
        .iter()
        .find(|(_, s)| s.approval.is_some())
        .unwrap()
        .0
        .clone();
    let store = SqliteStore::open(&path).unwrap();
    let trace = store
        .load(
            telemetry::TRACE_SCOPE,
            &telemetry::propagation_key("test-app", "approval"),
        )
        .unwrap()
        .unwrap();
    let trace: telemetry::TraceContext = serde_json::from_value(trace.value).unwrap();
    assert!(
        decide(
            &store,
            "test-app",
            "approval",
            &approval_step,
            "wrong",
            true
        )
        .is_err()
    );
    decide(
        &store,
        "test-app",
        "approval",
        &approval_step,
        "reviewer-verified",
        true,
    )
    .unwrap();
    assert!(
        decide(
            &store,
            "test-app",
            "approval",
            &approval_step,
            "reviewer-verified",
            true
        )
        .is_err()
    );
    let done = run_graph(
        &g,
        &store,
        &Host,
        "stable-release",
        "approval",
        json!({"action":"simulated-only"}),
        context(),
    )
    .unwrap();
    assert_eq!(done.status, RunStatus::Succeeded);
    assert_eq!(done.started_ms, paused.started_ms);
    assert!(done.ended_ms.is_some());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(effects.load(Ordering::SeqCst), 1);
    let signals = sink.0.lock().unwrap();
    let flow: Vec<_> = signals
        .iter()
        .filter(|s| s.context.trace_id == trace.trace_id)
        .collect();
    assert!(
        flow.iter()
            .filter(|s| s.operation == telemetry::WORKFLOW)
            .count()
            >= 2
    );
    let spans: std::collections::BTreeSet<_> = flow.iter().map(|s| &s.context.span_id).collect();
    assert_eq!(spans.len(), flow.len());
    assert!(
        flow.iter()
            .any(|s| s.operation == telemetry::STEP && s.parent_span_id.is_some())
    );
    assert!(flow.iter().any(|s| s.operation == telemetry::CHECKPOINT));
    assert!(flow.iter().all(|s| {
        s.duration_seconds >= 0.0
            && s.metric_labels()
                .iter()
                .all(|(k, _)| *k != telemetry::TRACE_ID_KEY)
    }));
    let rendered = format!("{flow:?}");
    assert!(!rendered.contains("simulated-only"));
    assert!(!rendered.contains("verified-person"));
    drop(signals);
    drop(store);
    let _ = std::fs::remove_file(path);
}
#[test]
fn ambiguous_effect_is_not_blindly_repeated() {
    let effects = Arc::new(AtomicUsize::new(0));
    let count = effects.clone();
    let mut n = node(
        "effect",
        TypedTask::<Value, Value, _>::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            Err(Error("crash after external effect".into()))
        }),
        Transition::End,
    );
    n.effect = Effect::Reconcile;
    let g = graph(vec![n]);
    let store = MemoryRunStore::default();
    assert_eq!(
        run_graph(&g, &store, &Host, "r", "ambiguous", Value::Null, context())
            .unwrap()
            .status,
        RunStatus::Failed
    );
    let retry = run_graph(&g, &store, &Host, "r", "ambiguous", Value::Null, context()).unwrap();
    assert!(retry.error.unwrap().contains("reconciliation"));
    assert_eq!(effects.load(Ordering::SeqCst), 1);
}

#[test]
fn retry_and_sqlite_reopen_preserve_every_attempt_input_output_and_error() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let task = TypedTask::new(move |value: u64| {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error("first attempt failed".into()));
        }
        Ok(value + 1)
    });
    let g = graph(vec![node("retry", task, Transition::End)]);
    let path = std::env::temp_dir().join(format!(
        "agent360-attempt-{}.sqlite",
        telemetry::TraceContext::fresh().trace_id
    ));
    {
        let store = SqliteStore::open(&path).unwrap();
        let failed = run_graph(&g, &store, &Host, "r", "retry", json!(4), context()).unwrap();
        assert_eq!(failed.status, RunStatus::Failed);
    }
    let store = SqliteStore::open(&path).unwrap();
    let done = run_graph(&g, &store, &Host, "r", "retry", json!(4), context()).unwrap();
    assert_eq!(done.status, RunStatus::Succeeded);
    let step = &done.steps["main/0:retry"];
    assert_eq!(step.attempt_history.len(), 2);
    let first = &step.attempt_history[0];
    let second = &step.attempt_history[1];
    assert_eq!(first.number, 1);
    assert_eq!(first.input, json!(4));
    assert_eq!(first.error.as_deref(), Some("first attempt failed"));
    assert_eq!(first.outcome, "failed");
    assert_eq!(second.number, 2);
    assert_eq!(second.input, json!(4));
    assert_eq!(second.output, Some(json!(5)));
    assert_eq!(second.outcome, "succeeded");
    assert!(first.finished_unix_ms.unwrap() >= first.started_unix_ms);
    assert!(second.finished_unix_ms.unwrap() >= second.started_unix_ms);
    drop(store);
    let reopened = SqliteStore::open(&path).unwrap();
    let saved = reopened
        .load("execution:test-app", "retry")
        .unwrap()
        .unwrap();
    let run: GraphRun = serde_json::from_value(saved.value).unwrap();
    assert_eq!(
        run.steps["main/0:retry"].attempt_history[0].error,
        first.error
    );
    drop(reopened);
    let _ = std::fs::remove_file(path);
}

#[test]
fn cancellation_preserves_completed_effects_and_is_terminal_on_replay() {
    let control = agent360_core::ExecutionControl::default();
    let cancel = control.clone();
    let later = Arc::new(AtomicUsize::new(0));
    let count = later.clone();
    let g = graph(vec![
        node(
            "effect",
            TypedTask::new(move |_: Value| {
                cancel.cancel();
                Ok(json!({"effect":"completed"}))
            }),
            Transition::Next("later".into()),
        ),
        node(
            "later",
            TypedTask::new(move |v: Value| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(v)
            }),
            Transition::End,
        ),
    ]);
    let store = MemoryRunStore::default();
    let mut invocation = context();
    invocation.control = Some(control);
    let run = run_graph(
        &g,
        &store,
        &Host,
        "release",
        "cancelled",
        json!(null),
        invocation.clone(),
    )
    .unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert_eq!(run.stop_reason, Some(agent360_core::StopReason::Cancelled));
    assert_eq!(later.load(Ordering::SeqCst), 0);
    assert_eq!(
        run.steps["main/0:effect"].output,
        Some(json!({"effect":"completed"}))
    );
    let replay = run_graph(
        &g,
        &store,
        &Host,
        "release",
        "cancelled",
        json!(null),
        invocation,
    )
    .unwrap();
    assert_eq!(run.events.len(), replay.events.len());
    assert_eq!(later.load(Ordering::SeqCst), 0);
}

#[test]
fn queued_deadline_survives_restart_and_prevents_approval_or_work() {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let mut n = node(
        "effect",
        TypedTask::new(move |v: Value| {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(v)
        }),
        Transition::End,
    );
    n.reviewer = Some("reviewer".into());
    let g = graph(vec![n]);
    let store = MemoryRunStore::default();
    let mut invocation = context();
    invocation.deadline_unix_ms = Some(agent360_core::unix_time_ms().saturating_sub(1));
    let queued = enqueue_graph(
        &g,
        &store,
        "release",
        "expired",
        json!(null),
        invocation.clone(),
    )
    .unwrap();
    assert!(queued.started_ms.is_none() && queued.ended_ms.is_none());
    // Mimic a new process with no live handle and an attempted deadline extension.
    invocation.deadline_unix_ms = Some(agent360_core::unix_time_ms() + 60_000);
    let run = run_graph(
        &g,
        &store,
        &Host,
        "release",
        "expired",
        json!(null),
        invocation,
    )
    .unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert!(run.ended_ms.is_some());
    assert!(run.execution_flow()["exit"].is_null());
    assert_eq!(
        run.stop_reason,
        Some(agent360_core::StopReason::DeadlineExceeded)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(run.steps.is_empty());
    assert!(
        decide(
            &store,
            "test-app",
            "expired",
            "main/0:effect",
            "reviewer",
            true
        )
        .is_err()
    );
}

#[test]
fn parallel_cancellation_preserves_started_branches_and_skips_join() {
    let control = agent360_core::ExecutionControl::default();
    let barrier = Arc::new(Barrier::new(2));
    let joins = Arc::new(AtomicUsize::new(0));
    let branch = |name: &'static str| {
        let barrier = barrier.clone();
        let control = control.clone();
        node(
            name,
            TypedTask::new(move |_: Value| {
                barrier.wait();
                control.cancel();
                Ok(json!(name))
            }),
            Transition::Next("join".into()),
        )
    };
    let called = joins.clone();
    let g = graph(vec![
        node(
            "fork",
            TypedTask::new(|v: Value| Ok(v)),
            Transition::Parallel {
                branches: BTreeMap::from([("a".into(), "a".into()), ("b".into(), "b".into())]),
                join: "join".into(),
            },
        ),
        branch("a"),
        branch("b"),
        node(
            "join",
            TypedTask::new(move |v: Value| {
                called.fetch_add(1, Ordering::SeqCst);
                Ok(v)
            }),
            Transition::End,
        ),
    ]);
    let mut invocation = context();
    invocation.control = Some(control);
    let run = run_graph(
        &g,
        &MemoryRunStore::default(),
        &Host,
        "release",
        "parallel-stop",
        json!(null),
        invocation,
    )
    .unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert_eq!(joins.load(Ordering::SeqCst), 0);
    assert_eq!(run.steps.values().filter(|s| s.output.is_some()).count(), 3);
}

fn map_graph(plan: ForEach, task: impl GraphTask + 'static) -> Graph {
    graph(vec![
        node("items", TypedTask::new(|v: Value| Ok(v)), plan.into()),
        node("body", task, Transition::Next("join".into())),
        node("join", TypedTask::new(|v: Value| Ok(v)), Transition::End),
    ])
}
#[test]
fn each_range_order_concurrency_and_collected_errors() {
    let active = Arc::new(AtomicUsize::new(0));
    let peak = active.clone();
    let max = Arc::new(AtomicUsize::new(0));
    let observed = max.clone();
    let barrier = Barrier::new(2);
    let g = map_graph(
        ForEach::range(7, -1, -2, "body", "join")
            .parallel(2)
            .collect_errors(),
        TypedTask::new(move |v: i64| {
            let count = peak.fetch_add(1, Ordering::SeqCst) + 1;
            observed.fetch_max(count, Ordering::SeqCst);
            barrier.wait();
            peak.fetch_sub(1, Ordering::SeqCst);
            if v == 5 {
                Err(Error("invalid review".into()))
            } else {
                Ok(v * 2)
            }
        }),
    );
    let run = run_graph(
        &g,
        &MemoryRunStore::default(),
        &Host,
        "r",
        "range",
        Value::Null,
        context(),
    )
    .unwrap();
    assert_eq!(max.load(Ordering::SeqCst), 2);
    assert_eq!(
        run.output,
        Some(
            json!([{"index":0,"output":14},{"index":1,"error":"invalid review"},{"index":2,"output":6},{"index":3,"output":2}])
        )
    );
}
#[test]
fn each_retry_skips_completed_null_and_preserves_duplicate_indices() {
    let calls = Arc::new(Mutex::new(vec![]));
    let seen = calls.clone();
    let g = map_graph(
        ForEach::list("body", "join"),
        TypedTask::new(move |v: u32| {
            let mut log = seen.lock().unwrap();
            log.push(v);
            if log.len() == 2 {
                Err(Error("retry".into()))
            } else {
                Ok(Value::Null)
            }
        }),
    );
    let store = MemoryRunStore::default();
    let run = || run_graph(&g, &store, &Host, "r", "retry", json!([4, 4, 6]), context()).unwrap();
    assert_eq!(run().status, RunStatus::Failed);
    let done = run();
    assert_eq!(done.output, Some(json!([null, null, null])));
    assert_eq!(done.steps["main/0:items/item:1/0:body"].attempts, 2);
    assert_eq!(*calls.lock().unwrap(), [4, 4, 4, 6]);
}
#[test]
fn each_checks_budget_source_and_empty_input() {
    let plan = || ForEach::list("body", "join");
    for p in [
        plan().parallel(0),
        plan().parallel(33),
        ForEach::range(0, 5, 0, "body", "join"),
        ForEach::list("join", "join"),
    ] {
        assert!(
            map_graph(p, TypedTask::new(|v: Value| Ok(v)))
                .validate()
                .is_err()
        );
    }
    for (p, input, success) in [
        (plan(), json!([]), true),
        (plan(), json!(false), false),
        (
            ForEach::range(0, i64::MAX, 1, "body", "join"),
            Value::Null,
            false,
        ),
        (ForEach::range(5, 5, 1, "body", "join"), Value::Null, true),
    ] {
        let g = map_graph(
            p,
            TypedTask::new(|_: Value| -> Result<Value> { panic!("unexpected iteration") }),
        );
        let result = run_graph(
            &g,
            &MemoryRunStore::default(),
            &Host,
            "r",
            "empty",
            input,
            context(),
        )
        .unwrap();
        assert_eq!(result.output == Some(json!([])), success);
        assert_eq!(result.status == RunStatus::Failed, !success);
    }
}
#[test]
fn each_approvals_resume_without_replaying_collected_error() {
    let mut g = map_graph(
        ForEach::list("body", "join").collect_errors(),
        TypedTask::new(|n: i32| {
            if n == 0 {
                Err(Error("zero".into()))
            } else {
                Ok(n)
            }
        }),
    );
    g.nodes.get_mut("body").unwrap().reviewer = Some("operator".into());
    let store = MemoryRunStore::default();
    let run = || run_graph(&g, &store, &Host, "r", "review", json!([0, 1]), context()).unwrap();
    for i in 0..2 {
        assert_eq!(run().status, RunStatus::WaitingForApproval);
        decide(
            &store,
            "test-app",
            "review",
            &format!("main/0:items/item:{i}/0:body"),
            "operator",
            true,
        )
        .unwrap();
    }
    let result = run();
    assert_eq!(
        result.output,
        Some(json!([{"index":0,"error":"zero"},{"index":1,"output":1}]))
    );
    assert_eq!(result.steps["main/0:items/item:0/0:body"].attempts, 1);
}

#[test]
fn each_parallel_failure_drains_window_and_retries_only_unfinished_items() {
    let counts = Arc::new([const { AtomicUsize::new(0) }; 4]);
    let calls = counts.clone();
    let mut g = map_graph(
        ForEach::range(0, 4, 1, "body", "join").parallel(2),
        TypedTask::new(move |i: usize| {
            let attempt = calls[i].fetch_add(1, Ordering::SeqCst);
            if i == 0 && attempt == 0 {
                Err(Error("retry item".into()))
            } else {
                Ok(i)
            }
        }),
    );
    let store = MemoryRunStore::default();
    let run = |g: &Graph| {
        run_graph(
            g,
            &store,
            &Host,
            "r",
            "parallel-items",
            Value::Null,
            context(),
        )
        .unwrap()
    };
    assert_eq!(run(&g).status, RunStatus::Failed);
    assert_eq!(
        counts.each_ref().map(|v| v.load(Ordering::SeqCst)),
        [1, 1, 0, 0]
    );
    g.nodes.get_mut("items").unwrap().next =
        ForEach::range(0, 6, 1, "body", "join").parallel(2).into();
    assert!(run(&g).error.unwrap().contains("plan changed"));
    g.nodes.get_mut("items").unwrap().next =
        ForEach::range(0, 4, 1, "body", "join").parallel(2).into();
    assert_eq!(run(&g).output, Some(json!([0, 1, 2, 3])));
    assert_eq!(
        counts.each_ref().map(|v| v.load(Ordering::SeqCst)),
        [2, 1, 1, 1]
    );
}
#[test]
fn each_does_not_convert_ambiguous_effects_to_results() {
    let mut g = map_graph(
        ForEach::list("body", "join").collect_errors(),
        TypedTask::new(|_: Value| -> Result<Value> { Err(Error("unknown delivery".into())) }),
    );
    g.nodes.get_mut("body").unwrap().effect = Effect::Reconcile;
    let store = MemoryRunStore::default();
    let run = || {
        run_graph(
            &g,
            &store,
            &Host,
            "r",
            "ambiguous",
            json!([1, 2]),
            context(),
        )
        .unwrap()
    };
    assert_eq!(run().status, RunStatus::Failed);
    assert!(run().error.unwrap().contains("requires reconciliation"));
}
