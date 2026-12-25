use agent360_sdk::{Effect, TypedStep};

/// Generate text with the configured agent. Delivery belongs to SDK Reply.
pub(crate) fn generate_response(agent: &str) -> TypedStep<String, String> {
    TypedStep::agent_key("generate-response", agent, Effect::Pure).definition("Generate Response")
}
