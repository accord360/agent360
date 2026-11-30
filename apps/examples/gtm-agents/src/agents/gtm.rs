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
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => Ok(ModelResponse::tool_call(
                "fixture",
                "call-1",
                QUALIFY_LEAD,
                serde_json::json!({
                    "company": "Acme", "seats": 30, "monthly_budget_usd": 1200
                }),
            )),
            Role::Tool => Ok(ModelResponse::text(
                "fixture",
                format!("Offline GTM qualification: {}", message.text_content()),
            )),
            _ => Err(Error("gtm fixture expects user or tool message".into()).into()),
        }
    }
}
