//! Checkpoint readers for versioned keyed notification batches.
//! These graphs are never added to the active application.
use crate::{
    ComponentCall, Contract, DeliveryInput, Effect, Error, FanOutInput, FanOutOptions, Graph,
    Input, LaunchConfig, Node, Result, Transition, tasks::CallTask,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// Retain exact historical graph identities only for the named webhook.
/// The current channel, delivery credentials and sender checks remain authoritative.
pub fn restore_notification_batches(
    config: &mut LaunchConfig,
    trigger: &str,
    [original, keyed]: [&str; 2],
    same_schema: &[&str],
) -> Result<()> {
    let hook = config
        .notification_webhooks
        .iter_mut()
        .find(|hook| hook.trigger == trigger)
        .ok_or_else(|| Error("missing notification webhook".into()))?;
    let mut previous = std::collections::BTreeMap::new();
    for (release, destination) in [original, keyed]
        .into_iter()
        .map(|r| (r, "notification-batch".to_owned()))
        .chain(
            same_schema
                .iter()
                .map(|r| (*r, format!("sdk.notify-group.{trigger}"))),
        )
    {
        if release.trim().is_empty()
            || release == config.runtime.release
            || previous.insert(release.to_owned(), destination).is_some()
        {
            return Err(Error("invalid notification recovery release".into()));
        }
    }
    if !hook.previous.is_empty()
        || config.recovery.iter().any(|(r, g)| {
            (r == original || r == keyed)
                && matches!(
                    g.id.as_str(),
                    "notification-batch" | "notification-delivery"
                )
        })
    {
        return Err(Error("duplicate notification recovery mapping".into()));
    }
    let sink = hook.sink.clone();
    let plans = keyed_plans(&sink)?;
    hook.previous = previous.into_iter().collect();
    retain_v1(config, original, &sink);
    config.recovery.extend(plans.map(|g| (keyed.to_owned(), g)));
    Ok(())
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
        nodes: nodes
            .into_iter()
            .map(|n| (n.id.clone(), n))
            .collect::<BTreeMap<_, _>>(),
        input,
        output: Contract::typed::<Value>(),
        max_steps: 4,
    }
}
// The retired definitions are needed only for stored checkpoints, receipts and plans.
fn keyed_plans(sink: &str) -> Result<[Graph; 2]> {
    use crate::{
        WorkflowBuilder,
        messaging::{notify_delivery, notify_keyed_group},
    };
    Ok([
        WorkflowBuilder::new("notification-delivery")
            .version("2")
            .then(notify_delivery("send", sink))
            .build()?,
        WorkflowBuilder::new("notification-batch")
            .version("2")
            .then(notify_keyed_group(
                "fan-out",
                sink,
                "notification-delivery",
                16,
            ))
            .build()?,
    ])
}

fn retain_v1(config: &mut LaunchConfig, release: &str, sink: &str) {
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
