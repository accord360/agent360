use agent360_sdk::{
    Application, ApplicationConfig, ComponentCall, Contract, DeliveryOutcome, DeliveryRequest,
    DeliverySink, FanOutOptions, Invocation, MemoryRunStore, RunStatus, SqliteStore, StateStore,
    StepHost, TaskOutcome, Transition, TypedTask, VerifiedCaller,
    outgoing::fixture_delivery::FixtureDelivery, tasks::CallTask,
};
use agent360_workflow_lab::{digest_app, digest_config, fixture_recipients, graph, node};
use serde_json::{Value, json};
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicUsize, Ordering},
};

fn operator() -> VerifiedCaller {
    VerifiedCaller::new("local-operator").unwrap()
}
fn context() -> Invocation {
    Invocation {
        caller: "owner".into(),
        ..Default::default()
    }
}
fn path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "fanout-{}.sqlite",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn cron_partial_failure_retry_preserves_summary_siblings_and_identity() {
    let (app, sink) = digest_app(Arc::new(MemoryRunStore::default()), true).unwrap();
    let first = app.tick(0).unwrap();
    let parent = &first[0].run.id;
    assert_eq!(first[0].run.status, RunStatus::Paused);
    assert_eq!(first[0].run.context.caller, "scheduler");
    assert!(sink.captures().unwrap().is_empty()); // parent released before any sends
    assert!(app.tick(0).unwrap().is_empty());
    app.resume_pending().unwrap();
    let before = app.graph_run(parent).unwrap();
    assert_eq!(before.status, RunStatus::Failed);
    let prep = before.steps.values().find(|s| s.node == "prepare").unwrap();
    assert_eq!(prep.attempts, 1);
    let join = before.steps.values().find(|s| s.node == "deliver").unwrap();
    assert_eq!(
        join.attempt_history
            .last()
            .unwrap()
            .output
            .as_ref()
            .unwrap()["children"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let children = app
        .child_runs(parent, &operator(), 0, 128)
        .unwrap()
        .children;
    assert_eq!(children.len(), 3);
    let failed = children
        .iter()
        .find(|c| c.status == RunStatus::Failed)
        .unwrap();
    let run = app.graph_run(&failed.run_id).unwrap();
    assert_eq!(run.context.caller, "scheduler");
    assert_eq!(run.context.control_root.as_deref(), Some(parent.as_str()));
    assert_eq!(
        run.context.deadline_unix_ms,
        before.context.deadline_unix_ms
    );
    app.resume_pending().unwrap();
    assert_eq!(
        sink.captures()
            .unwrap()
            .iter()
            .map(|c| c.attempts)
            .sum::<usize>(),
        3
    );
    assert_eq!(
        app.retry_child(parent, &failed.run_id, &operator())
            .unwrap()
            .status,
        RunStatus::Succeeded
    );
    let after = app.graph_run(parent).unwrap();
    assert_eq!(
        after
            .steps
            .values()
            .find(|s| s.node == "prepare")
            .unwrap()
            .attempts,
        1
    );
    let captures = sink.captures().unwrap();
    assert_eq!(captures.len(), 3);
    assert_eq!(captures.iter().map(|c| c.attempts).sum::<usize>(), 4);
    assert!(captures.iter().all(|c| c.receipt.is_some()));
    for child in children.iter().filter(|c| c.status == RunStatus::Succeeded) {
        assert_eq!(
            app.graph_run(&child.run_id)
                .unwrap()
                .steps
                .values()
                .next()
                .unwrap()
                .attempts,
            1
        );
    }
    assert!(
        app.child_runs(parent, &VerifiedCaller::new("stranger").unwrap(), 0, 128)
            .is_err()
    );
    assert!(app.child_runs(parent, &operator(), 0, 129).is_err());
    assert_eq!(
        app.child_runs(parent, &operator(), 1, 1)
            .unwrap()
            .children
            .len(),
        1
    );
    assert!(app.retry_child(parent, "unrelated", &operator()).is_err());
}

#[test]
fn sqlite_reopen_freezes_audience_and_repeated_tick_does_not_duplicate() {
    let path = path();
    let (parent, ids);
    {
        let (app, _) = digest_app(Arc::new(SqliteStore::open(&path).unwrap()), true).unwrap();
        parent = app.tick(0).unwrap()[0].run.id.clone();
        ids = app
            .child_runs(&parent, &operator(), 0, 128)
            .unwrap()
            .children
            .into_iter()
            .map(|c| c.run_id)
            .collect::<Vec<_>>();
        app.resume_pending().unwrap();
    }
    {
        let mut recipients = fixture_recipients();
        recipients.push("test-dana".into());
        let (config, sink) = digest_config(
            Arc::new(SqliteStore::open(&path).unwrap()),
            recipients,
            true,
        );
        let app = Application::from_config(config).unwrap();
        assert!(app.tick(0).unwrap().is_empty());
        let children = app
            .child_runs(&parent, &operator(), 0, 128)
            .unwrap()
            .children;
        assert_eq!(
            children
                .iter()
                .map(|c| c.run_id.clone())
                .collect::<Vec<_>>(),
            ids
        );
        let failed = children
            .iter()
            .find(|c| c.status == RunStatus::Failed)
            .unwrap();
        app.retry_child(&parent, &failed.run_id, &operator())
            .unwrap();
        assert_eq!(sink.captures().unwrap().len(), 3);
        let next = app.tick(86400).unwrap();
        assert_eq!(next.len(), 1);
        app.resume_pending().unwrap();
        assert_eq!(
            app.child_runs(&next[0].run.id, &operator(), 0, 128)
                .unwrap()
                .children
                .len(),
            4
        );
        assert_eq!(sink.captures().unwrap().len(), 7);
    }
    let _ = std::fs::remove_file(path);
}

fn batch_app(
    store: Arc<MemoryRunStore>,
    concurrency: usize,
) -> Application<'static, Arc<MemoryRunStore>> {
    let mut c = ApplicationConfig::new(store);
    c.runtime.operators.insert("local-operator".into());
    let mut child = graph(
        "child",
        vec![node(
            "echo",
            TypedTask::new(|n: u64| Ok(n)),
            Transition::End,
        )],
    );
    child.input = Contract::typed::<u64>();
    c.workflows.push(("child".into(), child));
    c.workflows.push((
        "parent".into(),
        graph(
            "parent",
            vec![node(
                "fan",
                CallTask(ComponentCall::FanOut {
                    workflow: "child".into(),
                    options: FanOutOptions {
                        max_children: 3,
                        concurrency,
                    },
                }),
                Transition::End,
            )],
        ),
    ));
    Application::from_config(c).unwrap()
}
#[test]
fn whole_batch_validation_and_empty_audience() {
    let store = Arc::new(MemoryRunStore::default());
    let app = batch_app(store.clone(), 2);
    for (id, input) in [
        (
            "dupe",
            json!({"items":[{"key":"a","input":1},{"key":"a","input":2}]}),
        ),
        (
            "invalid",
            json!({"items":[{"key":"a","input":1},{"key":"b","input":"wrong"}]}),
        ),
        ("blank", json!({"items":[{"key":" ","input":1}]})),
        (
            "oversize",
            json!({"items":(0..4).map(|i| json!({"key":i.to_string(),"input":i})).collect::<Vec<_>>()}),
        ),
    ] {
        assert_eq!(
            app.run_workflow("parent", id, input, context())
                .unwrap()
                .status,
            RunStatus::Failed
        );
    }
    assert!(store.list("fanout:local").unwrap().is_empty());
    let empty = app
        .run_workflow("parent", "empty", json!({"items":[]}), context())
        .unwrap();
    assert_eq!(empty.status, RunStatus::Succeeded);
    assert_eq!(empty.output.unwrap()["children"], json!([]));
    assert!(
        FanOutOptions {
            max_children: 1,
            concurrency: 2
        }
        .validate()
        .is_err()
    );
}

#[test]
fn partial_admission_recovery_and_conflicting_plan_replay() {
    let store = Arc::new(MemoryRunStore::default());
    let app = batch_app(store.clone(), 2);
    let input = json!({"items":[{"key":"a","input":1},{"key":"b","input":2}]});
    let parent = app
        .run_workflow("parent", "partial", input.clone(), context())
        .unwrap();
    let children = app
        .child_runs(&parent.id, &operator(), 0, 128)
        .unwrap()
        .children;
    // Model the crash boundary: durable plan exists but the second child was not admitted.
    // Use a forwarding store that hides the missing checkpoint on a fresh store instead of deleting state.
    let copy = Arc::new(MemoryRunStore::default());
    for scope in ["execution:local", "fanout:local", "telemetry_context"] {
        for (key, state) in store.list(scope).unwrap() {
            if key != children[1].run_id {
                copy.compare_exchange(scope, &key, None, state.value)
                    .unwrap();
            }
        }
    }
    let recovered = batch_app(copy, 2);
    recovered.resume_pending().unwrap();
    let after = recovered
        .child_runs(&parent.id, &operator(), 0, 128)
        .unwrap()
        .children;
    assert_eq!(
        after.iter().map(|c| &c.run_id).collect::<Vec<_>>(),
        children.iter().map(|c| &c.run_id).collect::<Vec<_>>()
    );
    assert!(after.iter().all(|c| c.status == RunStatus::Succeeded));
    let mut changed = input;
    changed["items"][0]["input"] = json!(9);
    let mut invocation = parent.context;
    invocation.step_id = "main/0:fan".into();
    invocation.run_id = parent.id;
    assert!(
        app.call(
            &ComponentCall::FanOut {
                workflow: "child".into(),
                options: FanOutOptions {
                    max_children: 3,
                    concurrency: 2
                }
            },
            changed,
            &invocation
        )
        .is_err()
    );
}

#[test]
fn durable_sink_dedup_conflict_and_script_resume() {
    let path = path();
    let request = DeliveryRequest {
        idempotency_key: "logical-send".into(),
        recipient: "test".into(),
        content: json!("hello"),
    };
    let first;
    {
        let sink = FixtureDelivery::new(Arc::new(SqliteStore::open(&path).unwrap()), "sink");
        first = sink.send(&request, &Invocation::default()).unwrap();
    }
    let sink = FixtureDelivery::new(Arc::new(SqliteStore::open(&path).unwrap()), "sink");
    assert_eq!(sink.send(&request, &Invocation::default()).unwrap(), first);
    assert_eq!(sink.captures().unwrap()[0].attempts, 1);
    let mut different = request;
    different.content = json!("changed");
    assert!(sink.send(&different, &Invocation::default()).is_err());
    let _ = std::fs::remove_file(path);
}

struct ConcurrentTask {
    active: Arc<AtomicUsize>,
    maximum: Arc<AtomicUsize>,
    barrier: Arc<Barrier>,
}
impl agent360_sdk::GraphTask for ConcurrentTask {
    fn execute(
        &self,
        input: Value,
        _: &dyn StepHost,
        _: &Invocation,
    ) -> agent360_sdk::Result<TaskOutcome> {
        let n = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.maximum.fetch_max(n, Ordering::SeqCst);
        self.barrier.wait();
        self.active.fetch_sub(1, Ordering::SeqCst);
        Ok(TaskOutcome::Completed(input))
    }
}
#[test]
fn local_workers_enforce_configured_concurrency() {
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));
    let mut c = ApplicationConfig::new(Arc::new(MemoryRunStore::default()));
    c.workflows.push((
        "child".into(),
        graph(
            "child",
            vec![node(
                "work",
                ConcurrentTask {
                    active,
                    maximum: maximum.clone(),
                    barrier: Arc::new(Barrier::new(2)),
                },
                Transition::End,
            )],
        ),
    ));
    c.workflows.push((
        "parent".into(),
        graph(
            "parent",
            vec![node(
                "fan",
                CallTask(ComponentCall::FanOut {
                    workflow: "child".into(),
                    options: FanOutOptions {
                        max_children: 4,
                        concurrency: 2,
                    },
                }),
                Transition::End,
            )],
        ),
    ));
    let app = Application::from_config(c).unwrap();
    let run=app.run_workflow("parent","concurrency",json!({"items":(0..4).map(|i| json!({"key":i.to_string(),"input":i})).collect::<Vec<_>>()}),context()).unwrap();
    assert_eq!(maximum.load(Ordering::SeqCst), 0);
    assert_eq!(run.status, RunStatus::Paused);
    app.resume_pending().unwrap();
    assert_eq!(maximum.load(Ordering::SeqCst), 2);
    assert_eq!(app.graph_run(&run.id).unwrap().status, RunStatus::Succeeded);
}

#[test]
fn root_cancel_and_deadline_stop_children_without_sends_or_retry() {
    for deadline in [false, true] {
        let (app, sink) = digest_app(Arc::new(MemoryRunStore::default()), true).unwrap();
        let run = app.tick(0).unwrap().remove(0).run;
        if deadline {
            // A separate application configured with an already-expired context exercises persisted deadlines.
            let app = batch_app(Arc::new(MemoryRunStore::default()), 1);
            let mut ctx = context();
            ctx.deadline_unix_ms = Some(1);
            let run = app
                .run_workflow(
                    "parent",
                    "expired",
                    json!({"items":[{"key":"a","input":1}]}),
                    ctx,
                )
                .unwrap();
            assert_eq!(run.status, RunStatus::Cancelled);
            assert!(app.retry_child(&run.id, "missing", &operator()).is_err());
        } else {
            app.cancel_run(&run.id, &operator()).unwrap();
            app.resume_pending().unwrap();
            assert_eq!(app.graph_run(&run.id).unwrap().status, RunStatus::Cancelled);
            assert!(
                app.child_runs(&run.id, &operator(), 0, 128)
                    .unwrap()
                    .children
                    .iter()
                    .all(|c| c.status == RunStatus::Cancelled)
            );
            assert!(sink.captures().unwrap().is_empty());
        }
    }
}

#[test]
fn uncertain_rejected_and_retry_after_are_not_blindly_replayed() {
    for outcome in [
        DeliveryOutcome::Uncertain {
            message: "unknown".into(),
        },
        DeliveryOutcome::Rejected {
            message: "no".into(),
        },
        DeliveryOutcome::Retryable {
            message: "later".into(),
            retry_at_unix_ms: Some(u64::MAX),
        },
    ] {
        let store = Arc::new(MemoryRunStore::default());
        let (mut config, _) = digest_config(store.clone(), vec!["test-alice".into()], false);
        let sink = Arc::new(
            FixtureDelivery::new(store.clone(), "classified")
                .script("test-alice", vec![outcome.clone()]),
        );
        config.delivery_sinks = vec![("fixture".into(), sink.clone())];
        let app = Application::from_config(config).unwrap();
        let parent = app.tick(0).unwrap()[0].run.id.clone();
        app.resume_pending().unwrap();
        let child = app
            .child_runs(&parent, &operator(), 0, 128)
            .unwrap()
            .children
            .remove(0);
        assert!(
            app.retry_child(&parent, &child.run_id, &operator())
                .is_err()
        );
        assert_eq!(sink.captures().unwrap()[0].attempts, 1);
        if matches!(outcome, DeliveryOutcome::Uncertain { .. }) {
            let (key, state) = store.list("delivery:digest-lab").unwrap().remove(0);
            assert!(
                app.reconcile_delivery(
                    &key,
                    state.revision,
                    DeliveryOutcome::Retryable {
                        message: "verified no effect".into(),
                        retry_at_unix_ms: None
                    },
                    &VerifiedCaller::new("stranger").unwrap()
                )
                .is_err()
            );
            app.reconcile_delivery(
                &key,
                state.revision,
                DeliveryOutcome::Retryable {
                    message: "verified no effect".into(),
                    retry_at_unix_ms: None,
                },
                &operator(),
            )
            .unwrap();
            assert_eq!(
                app.retry_child(&parent, &child.run_id, &operator())
                    .unwrap()
                    .status,
                RunStatus::Succeeded
            );
        }
    }
}

#[test]
fn approval_child_recovers_and_old_checkpoint_without_child_set_loads() {
    let store = Arc::new(MemoryRunStore::default());
    let (mut config, sink) = digest_config(store.clone(), vec!["test-alice".into()], false);
    config
        .workflows
        .iter_mut()
        .find(|(key, _)| key == "digest-delivery")
        .unwrap()
        .1
        .nodes
        .get_mut("send")
        .unwrap()
        .reviewer = Some("reviewer".into());
    let app = Application::from_config(config).unwrap();
    let parent = app.tick(0).unwrap()[0].run.id.clone();
    app.resume_pending().unwrap();
    let child = app
        .child_runs(&parent, &operator(), 0, 128)
        .unwrap()
        .children
        .remove(0);
    assert_eq!(child.status, RunStatus::WaitingForApproval);
    let run = app.graph_run(&child.run_id).unwrap();
    let step = run.steps.keys().next().unwrap();
    // Older serialized records lack the newly defaulted field.
    let mut old = serde_json::to_value(&run).unwrap();
    old["steps"][step]
        .as_object_mut()
        .unwrap()
        .remove("pending_children");
    let old: agent360_sdk::GraphRun = serde_json::from_value(old).unwrap();
    assert!(old.steps[step].pending_children.is_empty());
    assert!(old.steps[step].approval.is_some());
    app.decide(
        &child.run_id,
        step,
        &VerifiedCaller::new("reviewer").unwrap(),
        true,
    )
    .unwrap();
    app.resume_pending().unwrap();
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Succeeded);
    assert_eq!(sink.captures().unwrap().len(), 1);
}

struct PanicAfterCapture {
    sink: Arc<FixtureDelivery>,
    once: std::sync::atomic::AtomicBool,
}
impl DeliverySink for PanicAfterCapture {
    fn send(
        &self,
        request: &DeliveryRequest,
        context: &Invocation,
    ) -> agent360_sdk::Result<DeliveryOutcome> {
        let result = self.sink.send(request, context)?;
        assert!(
            !self.once.swap(false, Ordering::SeqCst),
            "simulated crash after capture before workflow checkpoint"
        );
        Ok(result)
    }
}
#[test]
fn interrupted_child_reuses_capture_and_reconciliation_preserves_receipt() {
    let store = Arc::new(MemoryRunStore::default());
    let (mut config, sink) = digest_config(store.clone(), vec!["test-alice".into()], false);
    config.delivery_sinks = vec![(
        "fixture".into(),
        Arc::new(PanicAfterCapture {
            sink: sink.clone(),
            once: std::sync::atomic::AtomicBool::new(true),
        }),
    )];
    let app = Application::from_config(config).unwrap();
    let parent = app.tick(0).unwrap()[0].run.id.clone();
    assert!(app.resume_pending().is_err());
    assert_eq!(sink.captures().unwrap().len(), 1);
    // A new host recovers the running child using the same logical send key.
    let (config, reopened_sink) = digest_config(store, vec!["test-alice".into()], false);
    let app = Application::from_config(config).unwrap();
    app.resume_pending().unwrap();
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Succeeded);
    assert_eq!(reopened_sink.captures().unwrap()[0].attempts, 1);
    let child = app
        .child_runs(&parent, &operator(), 0, 128)
        .unwrap()
        .children
        .remove(0);
    let run = app.graph_run(&child.run_id).unwrap();
    assert_eq!(
        run.steps.values().next().unwrap().attempt_history[0].outcome,
        "interrupted"
    );
}

#[test]
fn persisted_expiry_cancels_queued_children_and_blocks_failed_retry() {
    for fail in [false, true] {
        let store = Arc::new(MemoryRunStore::default());
        let (app, sink) = digest_app(store.clone(), true).unwrap();
        let parent = app.tick(0).unwrap()[0].run.id.clone();
        if fail {
            app.resume_pending().unwrap();
        }
        for (key, state) in store.list("execution:digest-lab").unwrap() {
            let mut v = state.value;
            v["context"]["deadline_unix_ms"] = json!(1);
            store
                .compare_exchange("execution:digest-lab", &key, Some(state.revision), v)
                .unwrap();
        }
        if fail {
            let child = app
                .child_runs(&parent, &operator(), 0, 128)
                .unwrap()
                .children
                .into_iter()
                .find(|c| c.status == RunStatus::Failed)
                .unwrap();
            assert!(
                app.retry_child(&parent, &child.run_id, &operator())
                    .is_err()
            );
        } else {
            app.resume_pending().unwrap();
            assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Cancelled);
            assert!(
                app.child_runs(&parent, &operator(), 0, 128)
                    .unwrap()
                    .children
                    .iter()
                    .all(|c| c.status == RunStatus::Cancelled)
            );
            assert!(sink.captures().unwrap().is_empty());
        }
    }
}

struct ControlledSink {
    sink: Arc<FixtureDelivery>,
    entered: Arc<Barrier>,
    proceed: Arc<Barrier>,
}
impl DeliverySink for ControlledSink {
    fn send(
        &self,
        request: &DeliveryRequest,
        context: &Invocation,
    ) -> agent360_sdk::Result<DeliveryOutcome> {
        let result = self.sink.send(request, context)?;
        self.entered.wait();
        self.proceed.wait();
        Ok(result)
    }
}
#[test]
fn cancellation_during_send_retains_effect_and_stops_later_children() {
    let store = Arc::new(MemoryRunStore::default());
    let (mut config, sink) = digest_config(store, fixture_recipients(), false);
    let entered = Arc::new(Barrier::new(2));
    let proceed = Arc::new(Barrier::new(2));
    config.delivery_sinks = vec![(
        "fixture".into(),
        Arc::new(ControlledSink {
            sink: sink.clone(),
            entered: entered.clone(),
            proceed: proceed.clone(),
        }),
    )];
    let parent_graph = &mut config
        .workflows
        .iter_mut()
        .find(|(key, _)| key == "daily-digest")
        .unwrap()
        .1;
    parent_graph.nodes.get_mut("deliver").unwrap().task =
        Arc::new(CallTask(ComponentCall::FanOut {
            workflow: "digest-delivery".into(),
            options: FanOutOptions {
                max_children: 128,
                concurrency: 1,
            },
        }));
    let app = Application::from_config(config).unwrap();
    let parent = app.tick(0).unwrap()[0].run.id.clone();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| app.resume_pending());
        entered.wait();
        app.cancel_run(&parent, &operator()).unwrap();
        proceed.wait();
        worker.join().unwrap().unwrap();
    });
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Cancelled);
    assert_eq!(sink.captures().unwrap().len(), 1);
    assert!(sink.captures().unwrap()[0].receipt.is_some());
    assert!(
        app.child_runs(&parent, &operator(), 0, 128)
            .unwrap()
            .children
            .iter()
            .all(|c| c.status == RunStatus::Cancelled)
    );
}

struct JoinCheckpointFailure {
    inner: MemoryRunStore,
    once: std::sync::atomic::AtomicBool,
}
impl StateStore for JoinCheckpointFailure {
    fn list(&self, s: &str) -> agent360_sdk::Result<Vec<(String, agent360_sdk::VersionedState)>> {
        self.inner.list(s)
    }
    fn load(&self, s: &str, k: &str) -> agent360_sdk::Result<Option<agent360_sdk::VersionedState>> {
        self.inner.load(s, k)
    }
    fn compare_exchange(
        &self,
        s: &str,
        k: &str,
        old: Option<u64>,
        v: Value,
    ) -> agent360_sdk::Result<u64> {
        if s == "execution:digest-lab"
            && v["workflow"] == "daily-digest"
            && v["status"] == "running"
            && self
                .inner
                .load(s, k)?
                .is_some_and(|state| state.value["status"] == "failed")
            && self.once.swap(false, Ordering::SeqCst)
        {
            return Err(agent360_sdk::Error(
                "simulated interrupted join checkpoint".into(),
            ));
        }
        self.inner.compare_exchange(s, k, old, v)
    }
}
impl agent360_sdk::RunStore for JoinCheckpointFailure {
    fn state_store(&self) -> Option<&dyn StateStore> {
        Some(self)
    }
    fn create(&self, r: agent360_sdk::RunRecord) -> agent360_sdk::Result<()> {
        self.inner.create(r)
    }
    fn get(&self, id: &str) -> agent360_sdk::Result<agent360_sdk::RunRecord> {
        self.inner.get(id)
    }
    fn save(&self, sequence: u64, r: agent360_sdk::RunRecord) -> agent360_sdk::Result<()> {
        self.inner.save(sequence, r)
    }
}
#[test]
fn accepted_retry_recovers_after_child_success_before_parent_join() {
    let store = Arc::new(JoinCheckpointFailure {
        inner: MemoryRunStore::default(),
        once: std::sync::atomic::AtomicBool::new(true),
    });
    let (app, sink) = digest_app(store.clone(), true).unwrap();
    let parent = app.tick(0).unwrap()[0].run.id.clone();
    app.resume_pending().unwrap();
    let child = app
        .child_runs(&parent, &operator(), 0, 128)
        .unwrap()
        .children
        .into_iter()
        .find(|c| c.status == RunStatus::Failed)
        .unwrap();
    assert!(
        app.retry_child(&parent, &child.run_id, &operator())
            .is_err()
    );
    assert_eq!(
        app.graph_run(&child.run_id).unwrap().status,
        RunStatus::Succeeded
    );
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Failed);
    let attempts = sink
        .captures()
        .unwrap()
        .iter()
        .map(|c| c.attempts)
        .sum::<usize>();
    let (app, sink) = digest_app(store, true).unwrap();
    app.resume_pending().unwrap();
    assert_eq!(app.graph_run(&parent).unwrap().status, RunStatus::Succeeded);
    assert_eq!(
        sink.captures()
            .unwrap()
            .iter()
            .map(|c| c.attempts)
            .sum::<usize>(),
        attempts
    );
}

#[test]
fn registration_ids_and_legacy_user_links_survive_restart() {
    let store = Arc::new(MemoryRunStore::default());
    store
        .compare_exchange(
            "runtime_users",
            &json!(["digest-lab", "local-operator"]).to_string(),
            None,
            json!({"id":"legacy-user","application":"digest-lab","principal":"local-operator"}),
        )
        .unwrap();
    let (app, _) = digest_app(store.clone(), false).unwrap();
    let user = app.ensure_user(&operator()).unwrap();
    assert_eq!(user.user_id, "legacy-user");
    assert_eq!(
        serde_json::to_value(user).unwrap()["user_id"],
        "legacy-user"
    );
    let parent = app.tick(0).unwrap()[0].run.clone();
    let registration = parent.context.triggered_workflow_id.clone().unwrap();
    assert_eq!(parent.context.trigger_event_id.as_deref(), Some("0"));
    for child in app
        .child_runs(&parent.id, &operator(), 0, 128)
        .unwrap()
        .children
    {
        let child = app.graph_run(&child.run_id).unwrap();
        assert_eq!(
            child.context.triggered_workflow_id.as_deref(),
            Some(registration.as_str())
        );
        let value = serde_json::to_value(child.context).unwrap();
        assert_eq!(value["parent_run_id"], parent.id);
        assert!(value.get("parent_run").is_none());
    }
    let (config, _) = digest_config(store.clone(), fixture_recipients(), false);
    Application::from_config(config).unwrap();
    assert_eq!(store.list("triggered_workflows").unwrap().len(), 1);
    assert_eq!(
        store.list("triggered_workflows").unwrap()[0].1.value["triggered_workflow_id"],
        registration
    );
    let (mut config, _) = digest_config(store, fixture_recipients(), false);
    config.triggers[0].1 = agent360_sdk::Trigger::Cron {
        expression: "0 0 1 * * * *".into(),
    };
    assert!(Application::from_config(config).is_err());
    let old:Invocation=serde_json::from_value(json!({"application":"digest-lab","caller":"scheduler","conversation":null,"addressed_agent":null,"author":null,"run_id":"child","step_id":"send","parent_step":null,"parent_run":"old-root"})).unwrap();
    assert_eq!(old.parent_run.as_deref(), Some("old-root"));
}

struct HoldParentCheckpoint {
    inner: MemoryRunStore,
    entered: Arc<Barrier>,
    proceed: Arc<Barrier>,
    once: std::sync::atomic::AtomicBool,
}
impl StateStore for HoldParentCheckpoint {
    fn list(&self, s: &str) -> agent360_sdk::Result<Vec<(String, agent360_sdk::VersionedState)>> {
        self.inner.list(s)
    }
    fn load(&self, s: &str, k: &str) -> agent360_sdk::Result<Option<agent360_sdk::VersionedState>> {
        self.inner.load(s, k)
    }
    fn compare_exchange(
        &self,
        s: &str,
        k: &str,
        old: Option<u64>,
        v: Value,
    ) -> agent360_sdk::Result<u64> {
        if s == "execution:digest-lab"
            && v["workflow"] == "daily-digest"
            && v["status"] == "paused"
            && self.once.swap(false, Ordering::SeqCst)
        {
            self.entered.wait();
            self.proceed.wait();
        }
        self.inner.compare_exchange(s, k, old, v)
    }
}
impl agent360_sdk::RunStore for HoldParentCheckpoint {
    fn state_store(&self) -> Option<&dyn StateStore> {
        Some(self)
    }
    fn create(&self, r: agent360_sdk::RunRecord) -> agent360_sdk::Result<()> {
        self.inner.create(r)
    }
    fn get(&self, id: &str) -> agent360_sdk::Result<agent360_sdk::RunRecord> {
        self.inner.get(id)
    }
    fn save(&self, s: u64, r: agent360_sdk::RunRecord) -> agent360_sdk::Result<()> {
        self.inner.save(s, r)
    }
}
#[test]
fn maintenance_does_not_race_an_active_parent_before_its_wait_checkpoint() {
    let entered = Arc::new(Barrier::new(2));
    let proceed = Arc::new(Barrier::new(2));
    let store = Arc::new(HoldParentCheckpoint {
        inner: MemoryRunStore::default(),
        entered: entered.clone(),
        proceed: proceed.clone(),
        once: std::sync::atomic::AtomicBool::new(true),
    });
    let (app, sink) = digest_app(store, false).unwrap();
    let parent = std::thread::scope(|scope| {
        let admission = scope.spawn(|| app.tick(0));
        entered.wait();
        assert!(app.resume_pending().unwrap().is_empty());
        assert!(sink.captures().unwrap().is_empty());
        proceed.wait();
        admission.join().unwrap().unwrap().remove(0).run
    });
    assert_eq!(parent.status, RunStatus::Paused);
    app.resume_pending().unwrap();
    assert_eq!(
        app.graph_run(&parent.id).unwrap().status,
        RunStatus::Succeeded
    );
}
