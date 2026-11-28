use crate::constants::QUALIFY_LEAD;
use agent360_sdk::{AgentContext, Error, ModelProvider, ModelRequest, ModelResponse, Result, Role};

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}

/// A scripted fixture for this fixed scenario, not a live LLM or a text parser.
pub(crate) struct GtmFixture;
impl ModelProvider for GtmFixture {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => Ok(ModelResponse::ToolCall {
                name: QUALIFY_LEAD.into(),
                arguments: serde_json::json!({
                    "company": "Acme", "seats": 30, "monthly_budget_usd": 1200
                }),
            }),
            Role::Tool => Ok(ModelResponse::Text {
                text: format!("Offline GTM qualification: {}", message.content),
            }),
            _ => Err(Error("gtm fixture expects user or tool message".into())),
        }
    }
}
