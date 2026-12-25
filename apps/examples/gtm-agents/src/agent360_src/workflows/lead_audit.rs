use crate::agent360_src::steps::graph::{calculation, step};
use agent360_sdk::ForEach;
use agent360_sdk::{Error, Graph, Transition, TypedTask};
use serde_json::{Value, json};
pub(crate) fn workflow() -> Graph {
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
    calculation("lead-audit", audit)
}
