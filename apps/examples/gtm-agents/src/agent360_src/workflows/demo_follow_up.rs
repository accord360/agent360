use crate::agent360_src::steps::graph::{graph, step};
use agent360_sdk::{Contract, Graph, Transition, TypedTask};

use crate::agent360_src::steps::internal_draft::draft;
pub(super) const FOLLOW_UP: &str = "demo-follow-up";
pub(crate) fn workflow() -> Graph {
    let merge = || Transition::Next("assemble".into());
    let follow_up = vec![
        step(
            "sales-context",
            TypedTask::new(|review: String| Ok(review)),
            Transition::Parallel {
                branches: std::collections::BTreeMap::from([
                    ("Agenda".into(), "demo-agenda".into()),
                    ("Discovery".into(), "discovery-questions".into()),
                ]),
                join: "assemble".into(),
            },
        ),
        step(
            "demo-agenda",
            TypedTask::new(|review: String| {
                Ok(format!(
                    "Demo agenda: confirm goals, walk through pricing, agree on next steps. Sales review: {review}"
                ))
            }),
            merge(),
        ),
        step(
            "discovery-questions",
            TypedTask::new(|_: String| {
                Ok("Who owns the evaluation? What is the rollout timeline?".to_string())
            }),
            merge(),
        ),
        step(
            "assemble",
            TypedTask::new(|parts: std::collections::BTreeMap<String, String>| {
                Ok(parts.into_values().collect::<Vec<_>>().join("\n"))
            }),
            Transition::Next("internal-draft".into()),
        ),
        draft(),
    ];
    graph(FOLLOW_UP, Contract::typed::<String>(), follow_up)
}
