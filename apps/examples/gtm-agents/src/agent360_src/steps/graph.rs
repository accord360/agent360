//! Shared construction helpers for explicit graph nodes.
use agent360_sdk::{Contract, Effect, Graph, GraphTask, Input, Node, Transition};
use serde_json::Value;
use std::sync::Arc;
pub(crate) fn step(id: &str, task: impl GraphTask + 'static, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(task),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Pure,
        reviewer: None,
    }
}
pub(crate) fn transform<I, O, F>(id: &str, next: Transition, apply: F) -> Node
where
    I: serde::de::DeserializeOwned + 'static,
    O: serde::Serialize + 'static,
    F: Fn(I) -> agent360_sdk::Result<O> + Send + Sync + 'static,
{
    step(id, agent360_sdk::TypedTask::new(apply), next)
}
pub(crate) fn graph(name: &str, input: Contract, steps: Vec<Node>) -> Graph {
    Graph {
        id: name.into(),
        version: "1".into(),
        start: steps[0].id.clone(),
        input,
        output: Contract::typed::<String>(),
        max_steps: 8,
        nodes: steps.into_iter().map(|s| (s.id.clone(), s)).collect(),
    }
}

pub(crate) fn calculation(name: &str, nodes: Vec<Node>) -> Graph {
    let mut flow = graph(name, Contract::typed::<Value>(), nodes);
    flow.output = Contract::typed::<Value>();
    flow.max_steps = 66;
    flow
}
