use agent360_sdk::{Error, Workflow, WorkflowBuilder, map};
use serde_json::{Value, json};

#[agent360_sdk::workflow(name = "capacity-plan")]
pub(crate) fn capacity_plan() -> Workflow<Value, Value> {
    Workflow::deferred(|ctx| {
        let window = map("planning-window", |event: Value| {
            event["scheduled_at"]
                .as_i64()
                .ok_or_else(|| Error("Expected scheduled_at in Unix seconds".into()))?;
            Ok(Vec::<Value>::new())
        });
        let estimate = map("estimate-day", |mut days: Vec<Value>| {
            let day = days.len() + 1;
            let slots = if day == 5 { 2 } else { 4 };
            days.push(json!({"day": day, "demo_slots": slots}));
            Ok(days)
        });
        let total = map("total-capacity", |days: Vec<Value>| {
            let slots: i64 = days.iter().filter_map(|d| d["demo_slots"].as_i64()).sum();
            Ok(json!({"slots": slots, "days": days}))
        });
        WorkflowBuilder::new(capacity_plan::NAME)
            .version("2")
            .max_steps(66)
            .start(agent360_sdk::builtins::START)
            .then(window)
            .iterate(
                ctx,
                "days-remaining",
                5,
                |days| days.len() < 5,
                estimate,
                total,
            )?
            .end(agent360_sdk::builtins::END)
    })
}
