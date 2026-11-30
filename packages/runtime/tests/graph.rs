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
    enqueue_graph(
        &g,
        &store,
        "release",
        "expired",
        json!(null),
        invocation.clone(),
    )
    .unwrap();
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
