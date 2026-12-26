//! Offline providers. The host selects these only in fixture mode.
use crate::{agent360_src::processors::lead_qualification, deployment::constants::QUALIFY_LEAD};
use agent360_sdk::{Error, ModelProvider, ModelRequest, ModelResponse, Role};

pub(crate) struct GtmFixture;
impl ModelProvider for GtmFixture {
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => {
                let intake = lead_qualification::Intake::from_request(request);
                if !intake.qualifying {
                    return Ok(ModelResponse::text(
                        &request.model,
                        "Offline GTM demo. To qualify a lead, please share the company name, seat count and monthly USD budget. The demo uses a local pricing example. Open-ended chat requires the Gemini provider.",
                    ));
                }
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

pub(crate) struct HrFixture;
impl ModelProvider for HrFixture {
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let prompt = request
            .messages
            .last()
            .map(|m| m.text_content())
            .unwrap_or_default();
        // The chat adapter wraps the current turn in private history and memory.
        // Never echo the full context into an offline answer.
        let context = serde_json::from_str::<serde_json::Value>(&prompt).ok();
        let question = context
            .as_ref()
            .and_then(|v| v["current"].as_str())
            .unwrap_or(&prompt);
        Ok(ModelResponse::text(
            "fixture",
            format!("Offline HR: {question}"),
        ))
    }
}
