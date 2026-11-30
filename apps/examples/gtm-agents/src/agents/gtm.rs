use crate::constants::QUALIFY_LEAD;
use agent360_sdk::{AgentContext, Error, ModelProvider, ModelRequest, ModelResponse, Result, Role};

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}

/// Deterministic offline replies using the same explicit lead intake as live mode.
pub(crate) struct GtmFixture;
impl ModelProvider for GtmFixture {
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => {
                let intake = super::lead_intake::Intake::from_request(request);
                let Some(lead) = intake.lead() else {
                    return Ok(ModelResponse::text(&request.model, intake.question()));
                };
                Ok(ModelResponse::tool_call(
                    "fixture",
                    "call-1",
                    QUALIFY_LEAD,
                    serde_json::to_value(lead).map_err(|e| Error(e.to_string()))?,
                ))
            }
            Role::Tool => Ok(ModelResponse::text(
                "fixture",
                format!("Offline GTM qualification: {}", message.text_content()),
            )),
            _ => Err(Error("gtm fixture expects user or tool message".into()).into()),
        }
    }
}
