use crate::agent360_src::steps::graph::{calculation, step};
use crate::constants::DEMO_OWNER;
use agent360_sdk::{Error, Graph, Transition, TypedTask};
use serde_json::{Value, json};
use std::sync::Arc;
pub(crate) fn workflow() -> Graph {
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
    calculation("discount-review", discount)
}
