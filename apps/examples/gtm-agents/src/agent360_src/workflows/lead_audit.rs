use agent360_sdk::{Each, Error, Indexed, ItemOutcome, Result, Workflow, WorkflowBuilder, map};
use serde_json::{Value, json};

fn validate_lead(row: Value) -> Result<Value> {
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
}

#[agent360_sdk::workflow(name = "lead-audit")]
pub(crate) fn lead_audit() -> Workflow<Value, Value> {
    Workflow::deferred(|ctx| {
        WorkflowBuilder::new(lead_audit::NAME)
            .version("2")
            .max_steps(66)
            .start(agent360_sdk::builtins::START)
            .then(map("check-batch", |rows: Value| match rows {
                Value::Array(rows) if (1..=64).contains(&rows.len()) => Ok(rows),
                _ => Err(Error("Supply 1 to 64 leads".into())),
            }))
            .for_each_collect_errors(
                ctx,
                Each::max_items(64).concurrency(3),
                map("validate-lead", validate_lead),
                map("quality-report", |rows: Vec<Indexed<Value>>| {
                    let invalid = rows
                        .iter()
                        .filter(|r| matches!(r.outcome, ItemOutcome::Error(_)))
                        .count();
                    Ok(json!({"invalid":invalid,"rows":rows}))
                }),
            )?
            .end(agent360_sdk::builtins::END)
    })
}
