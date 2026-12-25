use super::demo_follow_up::FOLLOW_UP;
use crate::agent360_src::steps::graph::{graph, step};
use agent360_sdk::{ComponentCall, tasks::CallTask};
use agent360_sdk::{Contract, Graph, Transition, TypedTask};
use serde_json::Value;
pub(crate) fn workflow() -> Graph {
    // A separate, untriggered workflow maps an ordered list of reviews through the existing child.
    let mut batch = graph(
        "batch-follow-up",
        Contract::typed::<Vec<String>>(),
        vec![
            step(
                "reviews",
                TypedTask::new(|reviews: Vec<String>| Ok(reviews)),
                agent360_sdk::ForEach::list("plan-review", "collect-plans")
                    .parallel(3)
                    .collect_errors()
                    .into(),
            ),
            step(
                "plan-review",
                CallTask(ComponentCall::Workflow {
                    key: FOLLOW_UP.into(),
                }),
                Transition::Next("collect-plans".into()),
            ),
            step(
                "collect-plans",
                TypedTask::new(|plans: Vec<Value>| Ok(plans)),
                Transition::End,
            ),
        ],
    );
    batch.output = Contract::typed::<Vec<Value>>();
    batch.max_steps = 66;
    batch
}
