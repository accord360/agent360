//! Explicit test notification webhook. No recurring live schedule or model call.
use crate::constants::{DEMO_OWNER, GTM, SLACK};
use agent360_sdk::{
    ComponentCall, Contract, DeliveryInput, Effect, FanOutInput, FanOutOptions, Graph, Input,
    LaunchConfig, Node, NotificationRoute, Result, Transition, Trigger, TriggeredWorkflow,
    tasks::CallTask,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};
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
        nodes: nodes
            .into_iter()
            .map(|n| (n.id.clone(), n))
            .collect::<BTreeMap<_, _>>(),
        input,
        output: Contract::typed::<Value>(),
        max_steps: 4,
    }
}
pub(crate) fn register(config: &mut LaunchConfig) -> Result<()> {
    let sink = "slack-notifications";
    config.notification_sinks.push((
        sink.into(),
        NotificationRoute::new(GTM, SLACK).allow_sender(DEMO_OWNER),
    ));
    use agent360_sdk::{
        WorkflowBuilder,
        messaging::{notify_delivery, notify_keyed_group},
    };
    config.workflows.push((
        "notification-delivery".into(),
        WorkflowBuilder::new("notification-delivery")
            .version("2")
            .then(notify_delivery("send", sink))
            .build()?,
    ));
    config.workflows.push((
        "notification-batch".into(),
        WorkflowBuilder::new("notification-batch")
            .version("2")
            .then(notify_keyed_group(
                "fan-out",
                sink,
                "notification-delivery",
                16,
            ))
            .build()?,
    ));
    config
        .triggers
        .push(("notification-test".into(), Trigger::Webhook));
    config.triggered_workflows.push(TriggeredWorkflow {
        trigger: "notification-test".into(),
        target: None,
        workflow: "notification-batch".into(),
        translate: Ok,
    });
    Ok(())
}

pub(crate) fn retain_previous(config: &mut LaunchConfig, release: &str) {
    let sink = "slack-notifications";
    config.recovery.push((
        release.into(),
        graph(
            "notification-delivery",
            vec![node(
                "send",
                ComponentCall::Delivery { sink: sink.into() },
                Transition::End,
            )],
            Contract::typed::<DeliveryInput>(),
        ),
    ));
    config.recovery.push((
        release.into(),
        graph(
            "notification-batch",
            vec![
                node(
                    "prepare",
                    ComponentCall::NotificationBatch { sink: sink.into() },
                    Transition::Next("fan-out".into()),
                ),
                node(
                    "fan-out",
                    ComponentCall::FanOut {
                        workflow: "notification-delivery".into(),
                        options: FanOutOptions {
                            max_children: 16,
                            concurrency: 2,
                        },
                    },
                    Transition::End,
                ),
            ],
            Contract::typed::<FanOutInput>(),
        ),
    ));
}
