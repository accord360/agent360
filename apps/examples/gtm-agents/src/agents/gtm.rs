use crate::constants::QUALIFY_LEAD;
use agent360_sdk::{AgentContext, Error, ModelProvider, ModelRequest, ModelResponse, Result, Role};

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    if let Some(answer) = super::follow_up::answer(&input, context.invocation) {
        context.invocation.check_control()?;
        return agent360_sdk::observe(agent360_sdk::telemetry::operation::POLICY, || Ok(answer));
    }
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

use agent360_sdk::ChatSurface;
use agent360_sdk::{AgentBuilder, MessageAgent, Model};

pub(crate) fn build(
    model: Model,
    calls: usize,
    qualification: std::sync::Arc<dyn agent360_sdk::Tool>,
) -> Result<MessageAgent<'static>> {
    let agent = AgentBuilder::new(crate::constants::GTM)
        .model(model)
        .instructions(super::lead_intake::INSTRUCTIONS.trim_end())
        .short_term_memory(8)
        .max_model_calls(calls)
        .shared_tool(qualification)
        .build()?;
    let mut registration = gtm::register(agent.into_options());
    registration.agent_mut().policy.thread_scoped_history = true;
    registration.agent_mut().name = "GTM Bot".into();
    Ok(MessageAgent::new(registration)
        .surface((crate::constants::WEB.into(), ChatSurface::Web))
        .surface((crate::constants::SLACK.into(), ChatSurface::Slack)))
}
