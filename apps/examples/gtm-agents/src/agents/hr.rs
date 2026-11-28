use agent360_sdk::{AgentContext, ModelProvider, ModelRequest, ModelResponse, Result};

/// Answers employee HR questions.
#[agent360_sdk::agent]
pub(crate) fn hr(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}

pub(crate) struct HrFixture;
impl ModelProvider for HrFixture {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        Ok(ModelResponse::Text {
            text: format!(
                "Offline HR: {}",
                request
                    .messages
                    .last()
                    .map(|m| m.content.as_str())
                    .unwrap_or("")
            ),
        })
    }
}
