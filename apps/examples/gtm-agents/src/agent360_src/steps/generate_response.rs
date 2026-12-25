use agent360_sdk::{Effect, MessageAgent, TypedStep};

/// Generate text with the configured agent. Delivery belongs to SDK Reply.
pub(crate) fn generate_response(agent: &MessageAgent<'_>) -> TypedStep<String, String> {
    TypedStep::agent("generate-response", agent.registration(), Effect::Pure)
        .definition("Generate Response")
}
