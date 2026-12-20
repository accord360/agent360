//! These flows only calculate results. No customer contact or business writes.
use super::pipeline::{graph, step};
use crate::constants::DEMO_OWNER;
use agent360_sdk::{
    Contract, Error, ForEach, LaunchConfig, Transition, Trigger, TriggeredWorkflow, TypedTask,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) fn register(config: &mut LaunchConfig) {
    let capacity = vec![
        step(
            "planning-window",
            TypedTask::new(|event: Value| {
                event["scheduled_at"]
                    .as_i64()
                    .ok_or_else(|| Error("Expected scheduled_at in Unix seconds".into()))
            }),
            ForEach::range(1, 6, 1, "estimate-day", "total-capacity").into(),
        ),
        step(
            "estimate-day",
            TypedTask::new(|day: i64| Ok(json!({"day":day,"demo_slots":if day==5 {2} else {4}}))),
            Transition::Next("total-capacity".into()),
        ),
        step(
            "total-capacity",
            TypedTask::new(|days: Vec<Value>| {
                Ok(
                    json!({"slots":days.iter().filter_map(|d|d["demo_slots"].as_i64()).sum::<i64>(),"days":days}),
                )
            }),
            Transition::End,
        ),
    ];
    let audit = vec![
        step(
            "check-batch",
            TypedTask::new(|rows: Vec<Value>| {
                if (1..=64).contains(&rows.len()) {
                    Ok(rows)
                } else {
                    Err(Error("Supply 1 to 64 leads".into()))
                }
            }),
            ForEach::list("validate-lead", "quality-report")
                .parallel(3)
                .collect_errors()
                .into(),
        ),
        step(
            "validate-lead",
            TypedTask::new(|row: Value| {
                let company = row["company"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| Error("Missing company".into()))?;
                let seats = row["seats"]
                    .as_u64()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| Error("Expected positive seats".into()))?;
                Ok(json!({"company":company,"seats":seats}))
            }),
            Transition::Next("quality-report".into()),
        ),
        step(
            "quality-report",
            TypedTask::new(|rows: Vec<Value>| {
                Ok(
                    json!({"invalid":rows.iter().filter(|r|r.get("error").is_some()).count(),"rows":rows}),
                )
            }),
            Transition::End,
        ),
    ];
    let mut review = step(
        "approve-discount",
        TypedTask::new(|percent: u64| Ok(json!({"discount":percent,"approved_by":"reviewer"}))),
        Transition::End,
    );
    review.reviewer = Some(DEMO_OWNER.into());
    let discount = vec![
        step(
            "check-policy",
            TypedTask::new(|request: Value| {
                request["percent"]
                    .as_u64()
                    .filter(|n| *n <= 100)
                    .ok_or_else(|| Error("Supply a whole percentage from 0 to 100".into()))
            }),
            Transition::Route {
                allowed: vec!["approve-discount".into(), "standard-discount".into()],
                select: Arc::new(|out| {
                    Ok(Some(
                        if out.as_u64().unwrap_or_default() > 10 {
                            "approve-discount"
                        } else {
                            "standard-discount"
                        }
                        .into(),
                    ))
                }),
            },
        ),
        review,
        step(
            "standard-discount",
            TypedTask::new(|percent: u64| Ok(json!({"discount":percent,"approved_by":"policy"}))),
            Transition::End,
        ),
    ];
    for (name, nodes, key, trigger, sample) in [
        (
            "capacity-plan",
            capacity,
            "daily-capacity",
            Trigger::Cron {
                expression: "0 0 9 * * *".into(),
            },
            Some(json!({"scheduled_at":32400})),
        ),
        (
            "lead-audit",
            audit,
            "lead-import",
            Trigger::Webhook,
            Some(json!([{"company":"Demo","seats":12},{"seats":0}])),
        ),
        (
            "discount-review",
            discount,
            "discount-request",
            Trigger::Webhook,
            None,
        ),
    ] {
        let (id, mut flow) = graph(name, Contract::typed::<Value>(), nodes);
        flow.output = Contract::typed::<Value>();
        flow.max_steps = 66;
        config.workflows.push((id, flow));
        config.triggers.push((key.into(), trigger));
        config.triggered_workflows.push(TriggeredWorkflow {
            trigger: key.into(),
            target: None,
            workflow: name.into(),
            translate: Ok,
        });
        if let Some(input) = sample {
            config
                .runtime
                .studio_tests
                .insert(format!("workflow/{name}"), input);
        }
    }
}
