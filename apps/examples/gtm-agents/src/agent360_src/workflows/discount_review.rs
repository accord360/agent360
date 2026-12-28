use crate::agent360_src::settings::constants::DEMO_OWNER;
use agent360_sdk::{Error, Workflow, WorkflowBuilder, map};
use serde_json::{Value, json};

#[agent360_sdk::workflow(name = "discount-review")]
pub(crate) fn discount_review() -> Workflow<Value, Value> {
    Workflow::deferred(|ctx| {
        WorkflowBuilder::new(discount_review::NAME)
            .max_steps(66)
            .start(agent360_sdk::builtins::START)
            .then(map("check-policy", |request: Value| {
                request["percent"]
                    .as_u64()
                    .filter(|n| *n <= 100)
                    .ok_or_else(|| Error("Supply a whole percentage from 0 to 100".into()))
            }))
            .conditional_paths(
                ctx,
                |percent| *percent > 10,
                map("approve-discount", |percent: u64| {
                    Ok(json!({"discount":percent,"approved_by":"reviewer"}))
                })
                .review_if(true, DEMO_OWNER),
                map("standard-discount", |percent: u64| {
                    Ok(json!({"discount":percent,"approved_by":"policy"}))
                }),
            )?
            .end(agent360_sdk::builtins::END)
    })
}
