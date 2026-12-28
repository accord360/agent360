//! Keep the illustrative seat calculator out of live Agent360 conversations.
use crate::agent360_src::settings::constants::QUALIFY_LEAD;
use agent360_sdk::{
    ContentBlock, DiagnosticReason, ModelProvider, ModelRequest, ModelResponse, ModelResult,
    policy_fallback,
};
use std::sync::Arc;

#[agent360_sdk::processor(name = "lead-qualification")]
pub(crate) fn lead_qualification() -> agent360_sdk::AgentProcessor {
    agent360_sdk::AgentProcessor::Model(guard)
}

fn guard(provider: Arc<dyn ModelProvider>) -> Arc<dyn ModelProvider> {
    #[cfg(test)]
    if provider.descriptor().id == "gtm-fixture" {
        return Arc::new(
            crate::agent360_src::project::qualification_demo::GroundedGtmProvider(provider),
        );
    }
    Arc::new(Agent360Sales(provider))
}

struct Agent360Sales(Arc<dyn ModelProvider>);

impl ModelProvider for Agent360Sales {
    fn descriptor(&self) -> agent360_sdk::ProviderDescriptor {
        self.0.descriptor()
    }
    fn capabilities(&self, model: &str) -> agent360_sdk::ModelCapabilities {
        self.0.capabilities(model)
    }
    fn reasoning_capabilities(&self, model: &str) -> agent360_sdk::ReasoningCapabilities {
        self.0.reasoning_capabilities(model)
    }
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        let mut sales = request.clone();
        // The explicit SDK demo commands can still invoke these tools by name.
        sales
            .tools
            .retain(|tool| !matches!(tool.name.as_str(), QUALIFY_LEAD | "qualify_batch"));
        self.preflight(&sales)?;
        let response = self.0.complete(&sales)?;
        // A provider can propose a tool it was never offered. Check the whole
        // response before returning any call to the SDK for execution.
        let mut prose = String::new();
        for block in &response.content {
            match block {
                ContentBlock::ToolCall { name, .. }
                    if !sales.tools.iter().any(|t| t.name == *name) =>
                {
                    policy_fallback(DiagnosticReason::QualificationGuard);
                    return Ok(ModelResponse::text(
                        &request.model,
                        "I can help evaluate Agent360 against one workflow. Which engineering problem should we look at?",
                    ));
                }
                ContentBlock::Text { text } => prose.push_str(text),
                _ => {}
            }
        }
        if contains_quote(&prose) {
            policy_fallback(DiagnosticReason::QualificationGuard);
            return Ok(ModelResponse::text(
                &request.model,
                "I don’t have approved Agent360 pricing. I can help scope a commercial discussion. Where would you deploy it?",
            ));
        }
        // Preserve provider continuation data for the SDK's normal tool loop.
        Ok(response)
    }
}

fn contains_quote(text: &str) -> bool {
    let lower = text
        .to_ascii_lowercase()
        .replace("agent360", "")
        .replace("agent 360", "");
    let has_amount = lower.chars().any(|c| c.is_ascii_digit());
    has_amount
        && (lower.contains(['$', '€', '£', '₹', '¥'])
            || lower
                .split(|c: char| !c.is_ascii_alphabetic())
                .any(|word| matches!(word, "usd" | "eur" | "gbp" | "inr" | "dollars" | "discount"))
            || [
                "per seat", "per user", "/seat", "/user", "% off", "/month", "/year",
            ]
            .iter()
            .any(|unit| lower.contains(unit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::tools::{
        plan_agent360_pilot::plan_agent360_pilot, qualify_lead::qualify_lead,
    };
    use agent360_sdk::{Message, Role};
    use serde_json::json;

    struct SalesProvider;
    impl ModelProvider for SalesProvider {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            assert_eq!(r.tools.len(), 1);
            assert_eq!(r.tools[0].name, "plan_agent360_pilot");
            let message = r.messages.last().unwrap();
            match message.text_content().as_str() {
                "Qualify Acme: 100 seats and USD 5000 monthly budget" => Ok(ModelResponse::text(
                    &r.model,
                    "Which workflow needs attention?",
                )),
                "propose a pilot" => Ok(ModelResponse::tool_call(
                    &r.model,
                    "pilot",
                    "plan_agent360_pilot",
                    json!({"goal":"inspect_runs","rust_readiness":"available"}),
                )),
                "invoke the demo" => Ok(ModelResponse::tool_call(
                    &r.model,
                    "demo",
                    QUALIFY_LEAD,
                    json!({}),
                )),
                _ => Ok(ModelResponse::text(
                    &r.model,
                    "Agent360 costs USD 25 per seat.",
                )),
            }
        }
    }

    fn turn(text: &str) -> ModelResponse {
        let mut r = ModelRequest::new("sales", vec![Message::text(Role::User, text)]);
        r.tools.push(qualify_lead::register().1.definition());
        r.tools.push(plan_agent360_pilot::register().1.definition());
        guard(Arc::new(SalesProvider)).complete(&r).unwrap()
    }

    #[test]
    fn sales_turn_passes_form_inputs_and_pilot_calls_through_the_provider() {
        let reply = turn("Qualify Acme: 100 seats and USD 5000 monthly budget");
        assert!(
            matches!(&reply.content[0], ContentBlock::Text {text} if text == "Which workflow needs attention?")
        );
        let reply = turn("propose a pilot");
        assert!(
            matches!(&reply.content[0], ContentBlock::ToolCall {name, id, ..} if name == "plan_agent360_pilot" && id == "pilot")
        );
    }

    #[test]
    fn rejects_unavailable_tools_and_invented_prices() {
        for input in ["invoke the demo", "price?"] {
            let reply = turn(input);
            assert!(
                matches!(&reply.content[0], ContentBlock::Text {text} if text.contains("Agent360") && !text.contains("25"))
            );
        }
        assert!(contains_quote("$2,500 monthly"));
        assert!(contains_quote("10% off"));
        assert!(!contains_quote("Agent360 can retry step 2."));
        assert!(!contains_quote(
            "Agent360 has no approved USD pricing here."
        ));
        assert!(!contains_quote(
            "Agent360 can inspect 2 neural model calls."
        ));
    }
}
