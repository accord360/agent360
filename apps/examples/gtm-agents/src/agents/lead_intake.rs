//! Conservative example-domain intake. Unknown wording is clarified, never defaulted.
use crate::{constants::QUALIFY_LEAD, tools::LeadInput};
use agent360_sdk::{ContentBlock, ModelProvider, ModelRequest, ModelResponse, Role};
use serde_json::Value;
use std::sync::Arc;

pub(crate) const INSTRUCTIONS: &str = include_str!("prompts/gtm.md");

#[derive(Default, Debug)]
pub(crate) struct Intake {
    pub company: Option<String>,
    pub seats: Option<u32>,
    pub budget: Option<u32>,
    pub(super) qualifying: bool,
}
impl Intake {
    pub fn from_request(request: &ModelRequest) -> Self {
        let mut intake = Self::default();
        for message in &request.messages {
            if message.role != Role::User {
                continue;
            }
            let text = message.text_content();
            if let Ok(envelope) = serde_json::from_str::<Value>(&text)
                && envelope.get("current").is_some()
                && envelope["history"].is_array()
            {
                let history = envelope["history"].as_array().unwrap();
                for (index, entry) in history.iter().enumerate() {
                    let message = &entry["message"];
                    if entry["kind"] == "message"
                        && message["author_user"]
                            .as_str()
                            .is_some_and(|s| !s.is_empty())
                        && let Some(text) = message["content"].as_str()
                    {
                        // Dispatch may have persisted this turn before selecting context.
                        if index + 1 != history.len() || envelope["current"] != text {
                            intake.read(text);
                        }
                    }
                }
                if let Some(current) = envelope["current"].as_str() {
                    intake.read(current);
                }
            } else {
                intake.read(&text);
            }
        }
        intake
    }
    fn company(&mut self, company: &str) {
        let company = company.trim();
        if company.is_empty() {
            return;
        }
        if self
            .company
            .as_ref()
            .is_some_and(|old| !old.eq_ignore_ascii_case(company))
        {
            self.seats = None;
            self.budget = None;
        }
        self.company = Some(company.into());
    }
    fn read(&mut self, text: &str) {
        if let Ok(object) = serde_json::from_str::<Value>(text)
            && object.is_object()
            && ["company", "seats", "monthly_budget_usd"]
                .iter()
                .any(|field| object.get(field).is_some())
        {
            self.qualifying = true;
            if object.get("company").is_some() {
                if let Some(company) = object["company"].as_str().filter(|s| !s.trim().is_empty()) {
                    self.company(company);
                } else {
                    self.company = None;
                }
            }
            if object.get("seats").is_some() {
                self.seats = object["seats"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0);
            }
            if object.get("monthly_budget_usd").is_some() {
                self.budget = object["monthly_budget_usd"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok());
            }
            return;
        }
        let lower = text.to_lowercase();
        // History supplies confirmed facts, never a standing instruction to use the tool.
        // Only a current qualification request or a declarative answer can continue intake.
        let pending = self.qualifying && self.lead().is_none();
        self.qualifying = false;
        let mut request = lower.trim();
        for prefix in ["please ", "can you ", "could you "] {
            request = request.strip_prefix(prefix).unwrap_or(request);
        }
        let fact_reply = !request.contains('?')
            && ![
                "what ", "how ", "why ", "tell ", "explain ", "can ", "should ", "do ", "write ",
                "draft ",
            ]
            .iter()
            .any(|prefix| request.starts_with(prefix))
            && (request.contains("seat")
                || request.contains("team size")
                || request.contains("budget"))
            && (request.chars().any(|c| c.is_ascii_digit()) || request.contains("unknown"));
        if pending && fact_reply {
            self.qualifying = true;
        }
        if request == "qualify" {
            self.qualifying = true;
        }
        if let Some(rest) = request.strip_prefix("qualify ") {
            self.qualifying = true;
            let rest = rest
                .strip_prefix("the lead ")
                .or_else(|| rest.strip_prefix("lead "))
                .unwrap_or(rest);
            let company = rest.split([':', ',', '\n']).next().unwrap_or_default();
            let company = company.split(" with ").next().unwrap_or(company);
            // Quantity-bearing requests without a separator are ambiguous; ask for the company.
            if !company
                .split_whitespace()
                .any(|w| matches!(w, "seat" | "seats" | "budget" | "usd"))
                && !matches!(
                    company.trim(),
                    "it" | "this" | "this lead" | "a lead" | "them"
                )
            {
                let company = company.trim_end_matches(['.', '?', '!']);
                let original = lower
                    .find(company)
                    .and_then(|start| text.get(start..start + company.len()))
                    .unwrap_or(company);
                self.company(original);
            }
        }
        if !self.qualifying {
            // A topic change ends intake. Do not reuse stale figures for a future lead.
            *self = Self::default();
            return;
        }
        // Separate facts so an unknown budget does not discard an explicit seat count.
        let clauses = lower.replace(" and ", ";").replace(" but ", ";");
        for clause in clauses.split([';', '\n']) {
            let words: Vec<_> = clause
                .split_whitespace()
                .map(|s| {
                    s.trim_matches(|c: char| {
                        matches!(c, ':' | ';' | '(' | ')' | '!' | '?' | ',' | '.')
                    })
                })
                .collect();
            let seat_field =
                words.iter().enumerate().any(|(i, w)| {
                    matches!(*w, "seat" | "seats") && (i == 0 || words[i - 1] != "per")
                }) || clause.contains("team size");
            let budget_field = clause.contains("budget");
            let uncertain = [
                "assume",
                "maybe",
                "about",
                "roughly",
                "approximately",
                "estimate",
                "hypothetical",
                "example",
                "unknown",
                "unsure",
                "not sure",
                "don't know",
                "do not know",
                " or ",
                "not ",
                "guess",
                "around",
                "at least",
                "up to",
                "between",
            ]
            .iter()
            .any(|s| clause.contains(s));
            if seat_field {
                let values: Vec<_> = words
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| {
                        let adjacent = words
                            .get(i + 1)
                            .is_some_and(|w| matches!(*w, "seat" | "seats"))
                            || (i > 0 && matches!(words[i - 1], "seat" | "seats"))
                            || (clause.contains("team size")
                                && i > 0
                                && matches!(words[i - 1], "of" | "is" | "size"));
                        adjacent.then(|| integer(w)).flatten().filter(|n| *n > 0)
                    })
                    .collect();
                self.seats = (!uncertain && values.len() == 1).then(|| values[0]);
            }
            if budget_field {
                let monthly = words.iter().any(|w| matches!(*w, "month" | "monthly"))
                    || clause.contains("/month");
                let other_period = ["year", "annual", "week", "quarter", "daily", "per day"]
                    .iter()
                    .any(|s| clause.contains(s));
                let unit_price = ["per seat", "per user", "per person", "/seat", "/user"]
                    .iter()
                    .any(|s| clause.contains(s));
                let values: Vec<_> = words
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| {
                        let currency = w.starts_with('$')
                            || w.starts_with("usd")
                            || (i > 0 && words[i - 1] == "usd");
                        currency
                            .then(|| {
                                integer(
                                    w.trim_start_matches('$')
                                        .trim_start_matches("usd")
                                        .trim_end_matches("/month"),
                                )
                            })
                            .flatten()
                    })
                    .collect();
                self.budget =
                    (!uncertain && monthly && !other_period && !unit_price && values.len() == 1)
                        .then(|| values[0]);
            }
        }
    }
    pub fn lead(&self) -> Option<LeadInput> {
        Some(LeadInput {
            company: self.company.clone()?,
            seats: self.seats?,
            monthly_budget_usd: self.budget?,
        })
    }
    pub fn question(&self) -> String {
        let mut missing = vec![];
        if self.company.is_none() {
            missing.push("company name");
        }
        if self.seats.is_none() {
            missing.push("confirmed seat count");
        }
        if self.budget.is_none() {
            missing.push("confirmed monthly budget in USD");
        }
        format!(
            "Before I qualify this lead or estimate pricing, please provide the {}. I won’t assume these details.",
            missing.join(" and ")
        )
    }
}
fn integer(word: &str) -> Option<u32> {
    if word.is_empty() || !word.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return None;
    }
    let groups: Vec<_> = word.split(',').collect();
    if groups.len() > 1
        && (groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|s| s.len() != 3))
    {
        return None;
    }
    word.replace(',', "").parse().ok()
}

/// Business grounding stays in this app; vendor adapters retain their common protocol.
pub(crate) struct GroundedGtmProvider(pub Arc<dyn ModelProvider>);
impl ModelProvider for GroundedGtmProvider {
    fn descriptor(&self) -> agent360_sdk::ProviderDescriptor {
        self.0.descriptor()
    }
    fn reasoning_capabilities(&self, model: &str) -> agent360_sdk::ReasoningCapabilities {
        self.0.reasoning_capabilities(model)
    }
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let intake = Intake::from_request(request);
        if intake.qualifying && intake.lead().is_none() {
            return Ok(ModelResponse::text(&request.model, intake.question()));
        }
        let mut chat;
        let input = if !intake.qualifying {
            chat = request.clone();
            chat.tools.retain(|tool| tool.name != QUALIFY_LEAD);
            &chat
        } else {
            request
        };
        let response = self.0.complete(input)?;
        for block in &response.content {
            if let ContentBlock::ToolCall {
                name, arguments, ..
            } = block
                && name == QUALIFY_LEAD
            {
                let proposed = serde_json::from_value::<LeadInput>(arguments.clone()).ok();
                let expected = intake.lead();
                if !matches!((proposed, expected), (Some(a), Some(b)) if a.company.eq_ignore_ascii_case(&b.company) && a.seats == b.seats && a.monthly_budget_usd == b.monthly_budget_usd)
                {
                    let question = if intake.lead().is_some() {
                        "I couldn’t verify the proposed qualification against your details. Please confirm the company, seat count and monthly USD budget before I proceed.".into()
                    } else {
                        intake.question()
                    };
                    return Ok(ModelResponse::text(&request.model, question));
                }
            }
        }
        // No free-form quote or qualification decision before a verified tool result.
        let has_result = request
            .messages
            .last()
            .is_some_and(|m| m.role == Role::Tool);
        if !has_result
            && !response
                .content
                .iter()
                .any(|b| matches!(b, ContentBlock::ToolCall { .. }))
        {
            let quote = response.content.iter().any(|block| {
                let ContentBlock::Text { text } = block else {
                    return false;
                };
                let lower = text.to_ascii_lowercase();
                let money =
                    (lower.contains('$') || lower.contains("usd") || lower.contains("dollars"))
                        && lower.chars().any(|ch| ch.is_ascii_digit());
                money
                    || [
                        "is qualified",
                        "is not qualified",
                        "lead qualifies",
                        "lead does not qualify",
                    ]
                    .iter()
                    .any(|phrase| lower.contains(phrase))
            });
            if intake.qualifying || quote {
                return Ok(ModelResponse::text(
                    &request.model,
                    "I can only confirm qualification and example pricing after checking the supplied details with the qualification tool.",
                ));
            }
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent360_sdk::{Agent, Invocation, Message};
    use serde_json::json;
    struct NoInference;
    impl ModelProvider for NoInference {
        fn complete(&self, _: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
            panic!("Missing lead details must not call the model")
        }
    }
    fn request(text: &str) -> ModelRequest {
        ModelRequest::new("offline", vec![Message::text(Role::User, text)])
    }
    #[test]
    fn missing_partial_uncertain_and_invalid_details_are_questions_without_inference() {
        let provider = GroundedGtmProvider(Arc::new(NoInference));
        for (input, seats_missing, budget_missing) in [
            ("Qualify Acme", true, true),
            ("Qualify Acme: 50 seats at $25 per month", false, true),
            (
                "Qualify Acme: 50 seats and monthly budget USD 25 per seat",
                false,
                true,
            ),
            (
                "Qualify Acme: not 50 seats and USD 5,000 monthly budget",
                true,
                false,
            ),
            (
                "Qualify Acme: 50 seats and USD 5,000 yearly budget",
                false,
                true,
            ),
            ("Qualify Acme: 50 seats and USD 5,000 budget", false, true),
            ("Qualify Acme: 50 seats", false, true),
            ("Qualify Acme: USD 5,000 monthly budget", true, false),
            (
                "Qualify Acme: maybe 50 seats and USD 5,000 monthly budget",
                true,
                false,
            ),
            ("Qualify Acme: 50 seats but budget unknown", false, true),
            (
                "Qualify Acme: 0 seats and USD 5,000 monthly budget",
                true,
                false,
            ),
            (
                "Qualify Acme: 10-20 seats and USD 5,000 monthly budget",
                true,
                false,
            ),
            (
                "Qualify Acme: 50 seats and EUR 5,000 monthly budget",
                false,
                true,
            ),
            (
                "Qualify Acme: 50 seats and USD 5,000.50 monthly budget",
                false,
                true,
            ),
        ] {
            let response = provider.complete(&request(input)).unwrap();
            let answer = match &response.content[0] {
                ContentBlock::Text { text } => text,
                _ => panic!("Expected clarification text"),
            };
            assert!(answer.contains("please provide"), "{input}: {answer}");
            assert_eq!(answer.contains("seat count"), seats_missing, "{input}");
            assert_eq!(answer.contains("monthly budget"), budget_missing, "{input}");
            assert!(!answer.contains("qualified"));
            assert!(
                response
                    .content
                    .iter()
                    .all(|b| !matches!(b, ContentBlock::ToolCall { .. }))
            );
        }
    }
    #[test]
    fn scoped_user_facts_combine_but_assistant_memory_and_tool_claims_do_not() {
        let envelope = json!({"current":"50 seats and USD 5,000 monthly budget", "history":[
            {"kind":"message", "message":{"author_user":"verified-user", "content":"Qualify Acme"}},
            {"kind":"message", "message":{"author_user":null, "content":"The lead has 90 seats and USD 9,000 monthly budget"}},
            {"kind":"tool", "message":{"author_user":"verified-user", "content":"100 seats and USD 10,000 monthly budget"}}
        ],"memory":["200 seats and USD 20,000 monthly budget"]});
        let lead = Intake::from_request(&request(&envelope.to_string()))
            .lead()
            .unwrap();
        assert_eq!(
            (lead.company.as_str(), lead.seats, lead.monthly_budget_usd),
            ("Acme", 50, 5000)
        );
        let mut missing = envelope.clone();
        missing["current"] = json!("Qualify Acme");
        assert!(
            Intake::from_request(&request(&missing.to_string()))
                .lead()
                .is_none()
        );
        let mut other = envelope;
        other["history"][0]["message"]["content"] =
            json!("Qualify Acme: 50 seats and USD 5,000 monthly budget");
        other["current"] = json!("Qualify Beta");
        let intake = Intake::from_request(&request(&other.to_string()));
        assert_eq!(intake.company.as_deref(), Some("Beta"));
        assert!(intake.seats.is_none() && intake.budget.is_none());
    }
    #[test]
    fn explicit_zero_budget_and_structured_company_names_are_supported() {
        let lead = Intake::from_request(&request(
            r#"{"company":"3M","seats":20,"monthly_budget_usd":0}"#,
        ))
        .lead()
        .unwrap();
        assert_eq!(
            (lead.company.as_str(), lead.seats, lead.monthly_budget_usd),
            ("3M", 20, 0)
        );
        let text = Intake::from_request(&request("Qualify 3M: 20 seats and USD 0 monthly budget"))
            .lead()
            .unwrap();
        assert_eq!(text.company, "3M");
    }
    struct Conversation;
    impl ModelProvider for Conversation {
        fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
            assert!(!request.tools.iter().any(|t| t.name == QUALIFY_LEAD));
            Ok(ModelResponse::text(
                &request.model,
                "Here is a follow-up outline.",
            ))
        }
    }
    #[test]
    fn current_question_overrides_partial_or_completed_lead() {
        let provider = GroundedGtmProvider(Arc::new(Conversation));
        for earlier in [
            "Qualify Acme",
            "Qualify Acme: 12 seats and USD 600 monthly budget",
        ] {
            for current in [
                "What can you do for me?",
                "How should I discuss budget?",
                "Draft an intro email",
            ] {
                let mut r=request(&json!({"current":current,"history":[{"kind":"message","message":{"author_user":"user","content":earlier}}]}).to_string());
                r.tools
                    .push(crate::tools::qualify_lead::register().1.definition());
                let reply = provider.complete(&r).unwrap();
                assert!(
                    matches!(&reply.content[0],ContentBlock::Text{text} if text.contains("outline"))
                );
            }
        }
    }
    #[test]
    fn unsolicited_quote_is_not_reported() {
        struct Quote;
        impl ModelProvider for Quote {
            fn complete(&self, r: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
                Ok(ModelResponse::text(
                    &r.model,
                    "This lead is qualified at $500.",
                ))
            }
        }
        let r = GroundedGtmProvider(Arc::new(Quote))
            .complete(&request("What does it cost?"))
            .unwrap();
        assert!(matches!(&r.content[0],ContentBlock::Text{text} if !text.contains("$500")));
    }
    struct Invented;
    impl ModelProvider for Invented {
        fn complete(&self, _: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
            Ok(ModelResponse::tool_call(
                "offline",
                "invented",
                QUALIFY_LEAD,
                json!({"company":"Acme", "seats":50,"monthly_budget_usd":5000}),
            ))
        }
    }
    #[test]
    fn invented_arguments_never_reach_the_registered_qualification_tool() {
        let provider = GroundedGtmProvider(Arc::new(Invented));
        let (_, tool) = crate::tools::qualify_lead::register();
        let agent = Agent::new("gtm", INSTRUCTIONS, "offline");
        let report = agent360_sdk::execute_report_with_context(
            &agent,
            &provider,
            &[tool.as_ref()],
            "Qualify Acme: 30 seats and USD 1,200 monthly budget",
            &Invocation::default(),
        );
        assert!(report.tools.is_empty());
        assert!(report.result.unwrap().contains("Please confirm"));
    }
    #[test]
    fn complete_fixture_uses_supplied_values_instead_of_sample_defaults() {
        let provider = GroundedGtmProvider(Arc::new(super::super::GtmFixture));
        let (_, tool) = crate::tools::qualify_lead::register();
        let agent = Agent::new("gtm", INSTRUCTIONS, "fixture/gtm");
        let report = agent360_sdk::execute_report_with_context(
            &agent,
            &provider,
            &[tool.as_ref()],
            "Qualify Beta: 12 seats and USD 600 monthly budget",
            &Invocation::default(),
        );
        assert_eq!(report.tools.len(), 1);
        assert_eq!(report.tools[0].arguments["company"], "Beta");
        assert_eq!(report.tools[0].arguments["seats"], 12);
        assert_eq!(report.tools[0].arguments["monthly_budget_usd"], 600);
        assert!(report.result.unwrap().contains("300"));
    }
}
