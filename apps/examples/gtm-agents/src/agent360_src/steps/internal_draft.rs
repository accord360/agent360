use super::graph::step;
use agent360_sdk::{Contract, Node, Transition};
use serde_json::Value;
pub(crate) fn draft() -> Node {
    step(
        "internal-draft",
        agent360_sdk::StepDefinition::new(
            "internal-draft",
            agent360_sdk::TypedIsolatedStep(
                agent360_sdk::IsolatedStep(|input| {
                    let body = input
                        .as_str()
                        .filter(|s| !s.trim().is_empty() && s.len() <= 8192)
                        .ok_or_else(|| {
                            agent360_sdk::Error("expected nonempty draft text".into())
                        })?;
                    Ok(Value::String(format!("Internal draft · {body}")))
                }),
                Contract::typed::<String>(),
                Contract::typed::<String>(),
            ),
        ),
        Transition::End,
    )
}
