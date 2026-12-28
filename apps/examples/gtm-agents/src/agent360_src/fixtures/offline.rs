//! Inspection requires model metadata but cannot perform inference.
#[cfg(test)]
use crate::{
    agent360_src::project::qualification_demo, agent360_src::settings::constants::QUALIFY_LEAD,
};
#[cfg(test)]
use agent360_sdk::Role;
use agent360_sdk::{Error, ModelProvider, ModelRequest, ModelResponse};

pub(crate) fn model() -> agent360_sdk::Model {
    let model = agent360_sdk::Model::new(InspectionOnly, "fixture/flash-lite");
    #[cfg(test)]
    let model = model.with_agent_fixtures(|id| match id {
        crate::agent360_src::settings::constants::GTM => {
            Ok(agent360_sdk::Model::new(GtmFixture, "fixture/gtm"))
        }
        crate::agent360_src::settings::constants::HR => {
            Ok(agent360_sdk::Model::new(HrFixture, "fixture/hr"))
        }
        _ => Err(Error("unknown fixture agent".into())),
    });
    model
}
struct InspectionOnly;
impl ModelProvider for InspectionOnly {
    fn complete(&self, _: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        Err(Error("source inspection cannot run models".into()).into())
    }
}

#[cfg(test)]
pub(crate) struct GtmFixture;
#[cfg(test)]
impl ModelProvider for GtmFixture {
    fn descriptor(&self) -> agent360_sdk::ProviderDescriptor {
        agent360_sdk::ProviderDescriptor {
            id: "gtm-fixture",
            tool_calls: true,
            ..Default::default()
        }
    }
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => {
                let intake = qualification_demo::Intake::from_request(request);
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

#[cfg(test)]
struct HrFixture;
#[cfg(test)]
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
