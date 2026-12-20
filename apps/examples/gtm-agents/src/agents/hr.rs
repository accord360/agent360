use agent360_sdk::{AgentContext, ModelProvider, ModelRequest, ModelResponse, Result};

/// Answers employee HR questions.
#[agent360_sdk::agent]
pub(crate) fn hr(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}

pub(crate) struct HrFixture;
impl ModelProvider for HrFixture {
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        Ok(ModelResponse::text(
            "fixture",
            format!(
                "Offline HR: {}",
                request
                    .messages
                    .last()
                    .map(|m| m.text_content())
                    .unwrap_or_default()
            ),
        ))
    }
}

use agent360_sdk::ChatSurface;
use agent360_sdk::{AgentBuilder, MessageAgent, Model};

pub(crate) fn build(model: Model, calls: usize) -> Result<MessageAgent<'static>> {
    let agent = AgentBuilder::new(crate::constants::HR)
        .model(model)
        .instructions(include_str!("prompts/hr.md").trim_end())
        .short_term_memory(8)
        .max_model_calls(calls)
        .build()?;
    let registration = hr::register(agent.into_options());

    Ok(MessageAgent::new(registration).surface((crate::constants::WEB.into(), ChatSurface::Web)))
}
