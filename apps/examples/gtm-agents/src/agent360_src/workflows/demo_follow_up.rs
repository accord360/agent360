use crate::agent360_src::steps::graph::{graph, transform};
use agent360_sdk::{Contract, Graph, Transition};

use crate::agent360_src::steps::internal_draft::draft;
pub(super) const FOLLOW_UP: &str = "demo-follow-up";
pub(crate) fn workflow() -> Graph {
    let merge = || Transition::Next("assemble".into());
    let follow_up = vec![
        transform(
            "sales-context",
            Transition::Parallel {
                branches: std::collections::BTreeMap::from([
                    ("Agenda".into(), "demo-agenda".into()),
                    ("Discovery".into(), "discovery-questions".into()),
                ]),
                join: "assemble".into(),
            },
            |review: String| Ok(review),
        ),
        transform("demo-agenda", merge(), |review: String| {
            Ok(format!(
                "Demo agenda: confirm goals, walk through pricing, agree on next steps. Sales review: {review}"
            ))
        }),
        transform("discovery-questions", merge(), |_: String| {
            Ok("Who owns the evaluation? What is the rollout timeline?".to_string())
        }),
        transform(
            "assemble",
            Transition::Next("internal-draft".into()),
            |parts: std::collections::BTreeMap<String, String>| {
                Ok(parts.into_values().collect::<Vec<_>>().join("\n"))
            },
        ),
        draft(),
    ];
    graph(FOLLOW_UP, Contract::typed::<String>(), follow_up)
}
