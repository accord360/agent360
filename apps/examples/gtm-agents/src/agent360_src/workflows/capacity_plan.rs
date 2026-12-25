use crate::agent360_src::steps::graph::{calculation, step};
use agent360_sdk::ForEach;
use agent360_sdk::{Error, Graph, Transition, TypedTask};
use serde_json::{Value, json};
pub(crate) fn workflow() -> Graph {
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
    calculation("capacity-plan", capacity)
}
