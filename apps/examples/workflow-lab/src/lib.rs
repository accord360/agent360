//! Credential-free scheduled digest harness, separate from the Python pricing lab.
use agent360_sdk::{
    Application, ApplicationConfig, ComponentCall, Contract, DeliveryOutcome, Effect,
    FanOutOptions, Graph, GraphTask, Input, Node, Result, RunStore, StateStore, Transition,
    Trigger, TriggeredWorkflow, TypedTask, outgoing::fixture_delivery::FixtureDelivery,
    tasks::CallTask,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub fn node(id: &str, task: impl GraphTask + 'static, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(task),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Idempotent,
        reviewer: None,
    }
}
pub fn graph(id: &str, nodes: Vec<Node>) -> Graph {
    Graph {
        id: id.into(),
        version: "1".into(),
        start: nodes[0].id.clone(),
        nodes: nodes
            .into_iter()
            .map(|n| (n.id.clone(), n))
            .collect::<BTreeMap<_, _>>(),
        input: Contract::typed::<Value>(),
        output: Contract::typed::<Value>(),
        max_steps: 8,
    }
}
pub fn digest_config<S: RunStore + StateStore + 'static>(
    store: Arc<S>,
    recipients: Vec<String>,
    scripted_failure: bool,
) -> (ApplicationConfig<'static, Arc<S>>, Arc<FixtureDelivery>) {
    let mut sink = FixtureDelivery::new(store.clone(), "digest-lab");
    if scripted_failure {
        sink = sink.script(
            "test-bob",
            vec![DeliveryOutcome::Retryable {
                message: "scripted safe fixture failure".into(),
                retry_at_unix_ms: None,
            }],
        );
    }
    let sink = Arc::new(sink);
    let mut config = ApplicationConfig::new(store);
    config.runtime.application = "digest-lab".into();
    config.runtime.release = "fixture-v1".into();
    config.runtime.operators.insert("local-operator".into());
    config.delivery_sinks.push(("fixture".into(), sink.clone()));
    config.workflows.push((
        "digest-delivery".into(),
        graph(
            "digest-delivery",
            vec![node(
                "send",
                CallTask(ComponentCall::Delivery {
                    sink: "fixture".into(),
                }),
                Transition::End,
            )],
        ),
    ));
    let prepare = node(
        "prepare",
        TypedTask::new(move |event: Value| {
            let summary = format!(
                "Harness daily digest: basic summary for UTC occurrence {}.",
                event["scheduled_at"]
            );
            Ok(
                json!({"items":recipients.iter().map(|recipient| json!({"key":recipient,"input":{"recipient":recipient,"content":summary}})).collect::<Vec<_>>()}),
            )
        }),
        Transition::Next("deliver".into()),
    );
    let fanout = node(
        "deliver",
        CallTask(ComponentCall::FanOut {
            workflow: "digest-delivery".into(),
            options: FanOutOptions::default(),
        }),
        Transition::End,
    );
    config.workflows.push((
        "daily-digest".into(),
        graph("daily-digest", vec![prepare, fanout]),
    ));
    config.triggers.push((
        "daily".into(),
        Trigger::Cron {
            expression: "0 0 0 * * * *".into(),
        },
    ));
    config.triggered_workflows.push(TriggeredWorkflow {
        trigger: "daily".into(),
        target: None,
        workflow: "daily-digest".into(),
        translate: Ok,
    });
    (config, sink)
}
pub fn fixture_recipients() -> Vec<String> {
    ["test-alice", "test-bob", "test-carol"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}
pub fn digest_app<S: RunStore + StateStore + 'static>(
    store: Arc<S>,
    fail: bool,
) -> Result<(Application<'static, Arc<S>>, Arc<FixtureDelivery>)> {
    let (config, sink) = digest_config(store, fixture_recipients(), fail);
    Ok((Application::from_config(config)?, sink))
}
