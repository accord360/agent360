use super::demo_follow_up::FOLLOW_UP;
use agent360_sdk::{Callable, Each, Effect, Indexed, Workflow, WorkflowBuilder, map};
use serde_json::{Value, json};

/// An untriggered batch runs the same child workflow once per review.
#[agent360_sdk::workflow(name = "batch-follow-up")]
pub(crate) fn batch_follow_up() -> Workflow<Vec<String>, Vec<Value>> {
    Workflow::deferred(|ctx| {
        WorkflowBuilder::new(batch_follow_up::NAME)
            .version("2")
            .max_steps(66)
            .start(agent360_sdk::builtins::START)
            .then(map("reviews", Ok::<Vec<String>, _>))
            .for_each_collect_errors(
                ctx,
                Each::max_items(64).concurrency(3),
                Callable::<String, String>::workflow(FOLLOW_UP)
                    .as_step("plan-review", Effect::Idempotent),
                map("collect-plans", |rows: Vec<Indexed<String>>| {
                    Ok(rows.into_iter().map(|r| json!(r)).collect::<Vec<_>>())
                }),
            )?
            .end(agent360_sdk::builtins::END)
    })
}
