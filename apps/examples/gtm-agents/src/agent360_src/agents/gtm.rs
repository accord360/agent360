use crate::constants::QUALIFY_LEAD;
use agent360_sdk::{AgentContext, Error, ModelProvider, ModelRequest, ModelResponse, Result, Role};
pub(crate) use lead_intake::GroundedGtmProvider;

/// Qualifies leads and recommends a sales follow-up.
#[agent360_sdk::agent]
pub(crate) fn gtm(input: String, context: &AgentContext<'_>) -> Result<String> {
    if let Some(answer) = follow_up::answer(&input, context.invocation) {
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
                let intake = lead_intake::Intake::from_request(request);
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

use crate::agent360_src::surfaces;
use agent360_sdk::{AgentBuilder, MessageAgent, Model};

pub(crate) fn build(
    model: Model,
    calls: usize,
    qualification: std::sync::Arc<dyn agent360_sdk::Tool>,
) -> Result<MessageAgent<'static>> {
    let agent = AgentBuilder::new(crate::constants::GTM)
        .model(model)
        .instructions(lead_intake::INSTRUCTIONS.trim_end())
        .short_term_memory(8)
        .max_model_calls(calls)
        .shared_tool(qualification)
        .build()?;
    let mut registration = gtm::register(agent.into_options());
    registration.agent_mut().policy.thread_scoped_history = true;
    registration.agent_mut().name = "GTM Bot".into();
    Ok(MessageAgent::new(registration)
        .surface(surfaces::web())
        .surface(surfaces::slack()))
}

mod lead_intake {
    //! Conservative example-domain intake. Unknown wording is clarified, never defaulted.
    use crate::{agent360_src::tools::LeadInput, constants::QUALIFY_LEAD};
    use agent360_sdk::{
        ContentBlock, ModelProvider, ModelRequest, ModelResponse, ProviderErrorKind, Role,
        ToolChoice,
    };
    use agent360_sdk::{DiagnosticReason, policy_fallback};
    use serde_json::Value;
    use std::sync::Arc;

    pub(super) const INSTRUCTIONS: &str = include_str!("prompts/gtm.md");

    #[derive(Default, Debug)]
    pub(super) struct Intake {
        pub company: Option<String>,
        pub seats: Option<u32>,
        pub budget: Option<u32>,
        pub(super) qualifying: bool,
        // Only an immediately preceding question can establish the omitted period.
        monthly_question: bool,
        form: bool,
    }
    impl Intake {
        pub fn from_request(request: &ModelRequest) -> Self {
            let mut intake = Self::default();
            for message in &request.messages {
                if message.role == Role::Assistant {
                    intake.monthly_question =
                        asks_monthly(&message.text_content().to_ascii_lowercase());
                }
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
                        if entry["kind"] == "message" && message["author_user"].is_null() {
                            let content = &message["content"];
                            let prompt = content
                                .as_str()
                                .or_else(|| content["text"].as_str())
                                .unwrap_or_default()
                                .to_ascii_lowercase();
                            intake.monthly_question = asks_monthly(&prompt);
                        }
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
        // Parse labelled answers as a single form. Never choose among competing values.
        fn read_form(&mut self, text: &str, monthly: bool) -> bool {
            let lines: Vec<_> = text
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let field = |line: &str| {
                line.split_once([':', '-', '–', '—'])
                    .map(|(k, _)| k.trim().to_ascii_lowercase())
                    .unwrap_or_default()
            };
            let is_label = |line: &str| {
                matches!(
                    field(line).as_str(),
                    "company"
                        | "company name"
                        | "seats"
                        | "seat count"
                        | "budget"
                        | "monthly budget"
                )
            };
            let Some(first) = lines.first() else {
                return false;
            };
            let bare = !is_label(first);
            let facts = &lines[usize::from(bare)..];
            if facts.is_empty() || !facts.iter().all(|line| is_label(line)) || text.contains('?') {
                return false;
            }
            let name = if first
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("qualify "))
            {
                first[8..].trim().trim_end_matches(':')
            } else {
                first
            };
            if bare && (!company_name(name) || first.contains(" or ")) {
                return false;
            }
            if !self.qualifying
                && !monthly
                && !bare
                && !facts.iter().any(|line| field(line).starts_with("company"))
            {
                return false;
            }
            if !self.qualifying || self.lead().is_some() || bare {
                *self = Self::default();
            }
            self.qualifying = true;
            self.form = true;
            let mut companies = Vec::new();
            if bare {
                companies.push(name);
            }
            let mut seats = Vec::new();
            let mut budgets = Vec::new();
            for line in facts {
                let key = field(line);
                let (_, value) = line.split_once([':', '-', '–', '—']).unwrap();
                let value = value.trim();
                match key.as_str() {
                    "company" | "company name" => companies.push(value),
                    "seats" | "seat count" => seats.push(integer(value).filter(|n| *n > 0)),
                    _ => budgets.push(monthly_usd(value, monthly || key == "monthly budget")),
                }
            }
            if let [name] = companies.as_slice()
                && company_name(name)
            {
                self.company(name);
            } else if !companies.is_empty() {
                *self = Self {
                    qualifying: true,
                    form: true,
                    ..Default::default()
                };
            }
            if !seats.is_empty() {
                self.seats = if seats.len() == 1 { seats[0] } else { None };
            }
            if !budgets.is_empty() {
                self.budget = if budgets.len() == 1 { budgets[0] } else { None };
            }
            true
        }
        fn read(&mut self, text: &str) {
            let monthly = std::mem::take(&mut self.monthly_question);
            self.form = false;
            if self.read_form(text, monthly) {
                return;
            }
            if let Ok(object) = serde_json::from_str::<Value>(text)
                && object.is_object()
                && ["company", "seats", "monthly_budget_usd"]
                    .iter()
                    .any(|field| object.get(field).is_some())
            {
                self.qualifying = true;
                if object.get("company").is_some() {
                    if let Some(company) =
                        object["company"].as_str().filter(|s| !s.trim().is_empty())
                    {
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
                    "what ", "how ", "why ", "tell ", "explain ", "can ", "should ", "do ",
                    "write ", "draft ",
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
                let seat_field = words.iter().enumerate().any(|(i, w)| {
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
                    self.budget = (!uncertain
                        && monthly
                        && !other_period
                        && !unit_price
                        && values.len() == 1)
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
                missing.push("company name (Company: …)");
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
    fn asks_monthly(text: &str) -> bool {
        text.contains("budget")
            && text.contains("month")
            && (text.contains("usd") || text.contains("dollar"))
            && !["annual", "yearly", "weekly", "per seat"]
                .iter()
                .any(|word| text.contains(word))
            && ["?", "provide", "share", "send", "confirm", "please", "need"]
                .iter()
                .any(|cue| text.contains(cue))
    }
    fn company_name(name: &str) -> bool {
        let lower = name.to_lowercase();
        name.len() <= 120
            && name.chars().any(char::is_alphabetic)
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " .&'-,".contains(c))
            && !matches!(
                lower.as_str(),
                "unknown" | "unsure" | "tbd" | "none" | "not sure" | "maybe" | "company"
            )
            && ![
                "maybe ", "assume ", "what ", "how ", "draft ", "ignore ", "example ", "please ",
                "can you ", "do not ", "thank", "write ", "tell ", "why ", "explain ",
            ]
            .iter()
            .any(|word| lower.starts_with(word))
    }
    fn monthly_usd(value: &str, monthly: bool) -> Option<u32> {
        let lower = value.to_ascii_lowercase();
        let explicit = [" monthly", " per month", "/month", "/mo"]
            .iter()
            .find_map(|suffix| lower.strip_suffix(suffix));
        if !monthly && explicit.is_none() {
            return None;
        }
        let amount = explicit.unwrap_or(&lower).trim();
        integer(
            amount
                .strip_prefix('$')
                .or_else(|| amount.strip_prefix("usd"))
                .or_else(|| amount.strip_suffix("usd"))?
                .trim(),
        )
    }

    fn integer(word: &str) -> Option<u32> {
        if word.is_empty() || !word.chars().all(|c| c.is_ascii_digit() || c == ',') {
            return None;
        }
        let groups: Vec<_> = word.split(',').collect();
        if groups.len() > 1
            && (groups[0].is_empty()
                || groups[0].len() > 3
                || groups[1..].iter().any(|s| s.len() != 3))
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
        fn capabilities(&self, model: &str) -> agent360_sdk::ModelCapabilities {
            self.0.capabilities(model)
        }
        fn reasoning_capabilities(&self, model: &str) -> agent360_sdk::ReasoningCapabilities {
            self.0.reasoning_capabilities(model)
        }
        fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
            self.preflight(request)?;
            let intake = Intake::from_request(request);
            if intake.qualifying && intake.lead().is_none() {
                policy_fallback(DiagnosticReason::QualificationMissing);
                return Ok(ModelResponse::text(&request.model, intake.question()));
            }
            let allowed = request.tools.iter().any(|tool| tool.name == QUALIFY_LEAD)
                && match &request.options.tool_choice {
                    ToolChoice::None => false,
                    ToolChoice::Named(name) => name == QUALIFY_LEAD,
                    _ => true,
                };
            let user_turn = request
                .messages
                .last()
                .is_some_and(|m| m.role == Role::User);
            let reply = |text: &str| Ok(ModelResponse::text(&request.model, text));
            if intake.qualifying && user_turn && !allowed {
                policy_fallback(DiagnosticReason::QualificationGuard);
                return reply(
                    "Qualification is unavailable for this agent. Ask the project owner to enable the qualification tool.",
                );
            }
            // A typed call still passes through normal registry, schema and invocation checks.
            // Never forward partial vendor arguments or repeat a call after a result.
            let grounded_call = |lead: LeadInput| {
                Ok(ModelResponse::tool_call(
                    &request.model,
                    "confirmed-lead",
                    QUALIFY_LEAD,
                    serde_json::json!(lead),
                ))
            };
            if user_turn
                && allowed
                && intake.form
                && let Some(lead) = intake.lead()
            {
                return grounded_call(lead);
            }
            if let Some(last) = request.messages.last()
                && last.role == Role::Tool
                && let [
                    ContentBlock::ToolResult {
                        name,
                        result,
                        is_error,
                        ..
                    },
                ] = last.content.as_slice()
                && name == QUALIFY_LEAD
            {
                if !is_error
                    && let Some(lead) = intake.lead()
                    && result["company"] == lead.company
                    && let (Some(qualified), Some(estimate)) = (
                        result["qualified"].as_bool(),
                        result["estimated_monthly_usd"].as_u64(),
                    )
                {
                    let prefix = if request.model.starts_with("fixture") {
                        "Offline GTM qualification: "
                    } else {
                        ""
                    };
                    return reply(&format!(
                        "{prefix}{} is {} for {} seats. Illustrative example pricing is USD {estimate} per month against a confirmed monthly budget of USD {}. Next step: {}.",
                        lead.company,
                        if qualified {
                            "qualified"
                        } else {
                            "not qualified"
                        },
                        lead.seats,
                        lead.monthly_budget_usd,
                        result["next_step"]
                            .as_str()
                            .unwrap_or("Review the assessment")
                    ));
                }
                return reply(
                    "I couldn’t verify the tool result. No qualification or price can be confirmed. Please review the lead details with the project owner.",
                );
            }
            let mut chat;
            let input = if !intake.qualifying {
                chat = request.clone();
                chat.tools.retain(|tool| tool.name != QUALIFY_LEAD);
                &chat
            } else {
                request
            };
            let response = match self.0.complete(input) {
                Err(e)
                    if e.kind == ProviderErrorKind::UnsupportedContent
                        && e.provider == "gemini"
                        && e.detail == Some("malformed_function_call") =>
                {
                    policy_fallback(DiagnosticReason::QualificationGuard);
                    if user_turn
                        && allowed
                        && let Some(lead) = intake.lead()
                    {
                        return grounded_call(lead);
                    }
                    return reply(
                        "I couldn’t complete that request. For qualification, send the company name, seat count and monthly budget in USD. For another task, please rephrase your request.",
                    );
                }
                other => other?,
            };
            if response
                .content
                .iter()
                .filter(|b| matches!(b,ContentBlock::ToolCall{name,..} if name==QUALIFY_LEAD))
                .count()
                > 1
            {
                policy_fallback(DiagnosticReason::QualificationMismatch);
                return reply(
                    "I received more than one qualification request. Please confirm one company, seat count and monthly USD budget at a time.",
                );
            }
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
                        policy_fallback(DiagnosticReason::QualificationMismatch);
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
                    policy_fallback(DiagnosticReason::QualificationGuard);
                    if user_turn
                        && allowed
                        && let Some(lead) = intake.lead()
                    {
                        return grounded_call(lead);
                    }
                    return reply(
                        "I can help qualify leads and draft follow-ups. For example pricing, please share the company name, seat count and confirmed monthly budget in USD.",
                    );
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
            let text =
                Intake::from_request(&request("Qualify 3M: 20 seats and USD 0 monthly budget"))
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
                    r.tools.push(
                        crate::agent360_src::tools::qualify_lead::register()
                            .1
                            .definition(),
                    );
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
            let (_, tool) = crate::agent360_src::tools::qualify_lead::register();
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

        fn thread(reply: &str) -> String {
            json!({"history":[
            {"kind":"message","message":{"author_user":"synthetic","content":"What can you help with?"}},
            {"kind":"message","message":{"author_user":null,"content":{"text":"Please share the company name, seat count and monthly USD budget."}}},
            {"kind":"message","message":{"author_user":"synthetic","content":reply}}
        ],"current":reply}).to_string()
        }

        #[test]
        fn slack_form_uses_registered_tool_once_and_never_guesses_period() {
            let (_, tool) = crate::agent360_src::tools::qualify_lead::register();
            let agent = Agent::new("gtm", INSTRUCTIONS, "offline");
            let provider = GroundedGtmProvider(Arc::new(NoInference));
            let reply = "Northwind Labs\nSeats - 100\nBudget - 5000 USD";
            let report = agent360_sdk::execute_report_with_context(
                &agent,
                &provider,
                &[tool.as_ref()],
                &thread(reply),
                &Invocation::default(),
            );
            assert_eq!(report.tools.len(), 1);
            assert_eq!(
                report.tools[0].arguments,
                json!({"company":"Northwind Labs","seats":100,"monthly_budget_usd":5000})
            );
            let result = report.result.unwrap();
            assert!(result.contains("is qualified") && result.contains("2500"));
            assert!(Intake::from_request(&request(reply)).budget.is_none());
            for (facts, missing) in [
                (
                    "Northwind Labs\nSeats - 100\nBudget - 5000 USD annually",
                    "monthly budget",
                ),
                (
                    "Northwind Labs\nSeats - 100\nBudget - 5000 EUR",
                    "monthly budget",
                ),
                (
                    "Northwind Labs\nSeats - 100 or 200\nBudget - 5000 USD",
                    "seat count",
                ),
                (
                    "Northwind Labs\nSeats - 100\nSeats - 200\nBudget - 5000 USD",
                    "seat count",
                ),
                ("Seats - 100\nBudget - 5000 USD", "company name"),
            ] {
                let intake = Intake::from_request(&request(&thread(facts)));
                assert!(intake.lead().is_none());
                assert!(intake.question().contains(missing));
                assert!(!intake.question().contains(" and "));
            }
            let mut disabled = request(&thread(reply));
            disabled.tools.push(tool.definition());
            disabled.options.tool_choice = ToolChoice::None;
            let response = provider.complete(&disabled).unwrap();
            assert!(
                matches!(&response.content[0],ContentBlock::Text{text} if text.contains("unavailable"))
            );
        }
        #[test]
        fn malformed_calls_recover_only_from_complete_confirmed_facts() {
            struct Malformed;
            impl ModelProvider for Malformed {
                fn complete(&self, _: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
                    Err(agent360_sdk::ProviderError::new(
                        "gemini",
                        ProviderErrorKind::UnsupportedContent,
                    )
                    .with_detail("malformed_function_call"))
                }
            }
            let provider = GroundedGtmProvider(Arc::new(Malformed));
            let (_, tool) = crate::agent360_src::tools::qualify_lead::register();
            let agent = Agent::new("gtm", INSTRUCTIONS, "offline");
            let report = agent360_sdk::execute_report_with_context(
                &agent,
                &provider,
                &[tool.as_ref()],
                "Qualify Northwind: 12 seats and USD 600 monthly budget",
                &Invocation::default(),
            );
            assert_eq!(report.tools.len(), 1);
            assert!(report.result.unwrap().contains("300"));
            let response = provider.complete(&request("Can you help?")).unwrap();
            assert!(
                matches!(&response.content[0],ContentBlock::Text{text} if text.contains("rephrase"))
            );
        }
        #[test]
        fn ungrounded_quote_is_replaced_by_one_verified_result() {
            struct Ungrounded;
            impl ModelProvider for Ungrounded {
                fn complete(&self, req: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
                    Ok(ModelResponse::text(
                        &req.model,
                        "The lead qualifies for $99999.",
                    ))
                }
            }
            let provider = GroundedGtmProvider(Arc::new(Ungrounded));
            let (_, tool) = crate::agent360_src::tools::qualify_lead::register();
            let agent = Agent::new("gtm", INSTRUCTIONS, "offline");
            let report = agent360_sdk::execute_report_with_context(
                &agent,
                &provider,
                &[tool.as_ref()],
                "Qualify Northwind: 12 seats and USD 600 monthly budget",
                &Invocation::default(),
            );
            assert_eq!(report.tools.len(), 1);
            let result = report.result.unwrap();
            assert!(result.contains("300"));
            assert!(!result.contains("99999"));
        }
        #[test]
        fn complete_fixture_uses_supplied_values_instead_of_sample_defaults() {
            let provider = GroundedGtmProvider(Arc::new(super::super::GtmFixture));
            let (_, tool) = crate::agent360_src::tools::qualify_lead::register();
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
}

mod follow_up {
    //! Read-only continuations of a completed assessment. Match only the outer
    //! envelope selected by the host, never JSON embedded in a chat message.
    use crate::{
        agent360_src::tools::LeadInput,
        constants::{GTM, QUALIFY_LEAD},
    };
    use agent360_sdk::Invocation;
    use serde_json::Value;

    #[derive(Clone, Copy)]
    enum Intent {
        Next,
        Recap,
        Change,
    }

    fn intent(text: &str) -> Option<Intent> {
        let text = text
            .trim()
            .trim_end_matches(['!', '.', '?'])
            .to_ascii_lowercase()
            .replace(',', " ");
        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let phrase = normalized.strip_prefix("please ").unwrap_or(&normalized);
        let phrase = phrase.strip_suffix(" please").unwrap_or(phrase);
        match phrase {
            "yes"
            | "yeah"
            | "yep"
            | "sure"
            | "ok"
            | "okay"
            | "yes do it"
            | "yes do that"
            | "yes let's do it"
            | "yes prepare the demo agenda"
            | "yes draft it"
            | "yes please do"
            | "yes please go ahead"
            | "go ahead"
            | "yes go ahead"
            | "do it"
            | "proceed"
            | "yes proceed"
            | "next steps"
            | "what next"
            | "what's next"
            | "what are the next steps"
            | "prepare the agenda"
            | "prepare the demo agenda"
            | "draft the agenda"
            | "draft the demo agenda"
            | "show me the agenda" => Some(Intent::Next),
            "why"
            | "why is it qualified"
            | "why is it not qualified"
            | "explain"
            | "explain that"
            | "explain the assessment"
            | "show the assessment"
            | "what was the estimate"
            | "what is the price"
            | "how much is that"
            | "recap"
            | "summary"
            | "summarize"
            | "summarize that"
            | "what about pricing"
            | "how did you calculate that" => Some(Intent::Recap),
            _ if !phrase.starts_with("qualify ")
                && !text.contains('\n')
                && ([
                    "what if ",
                    "change ",
                    "actually ",
                    "instead ",
                    "make it ",
                    "update ",
                    "what about ",
                    "now ",
                ]
                .iter()
                .any(|prefix| phrase.starts_with(prefix))
                    || phrase.starts_with("seats")
                    || phrase.starts_with("budget")
                    || phrase.starts_with("company")
                    || phrase.chars().next().is_some_and(|c| c.is_ascii_digit())) =>
            {
                Some(Intent::Change)
            }
            _ => None,
        }
    }

    fn user<'a>(entry: &'a Value, ctx: &Invocation) -> Option<&'a Value> {
        let m = &entry["message"];
        (entry["kind"] == "message"
            && m["target"] == GTM
            && m["author"] == ctx.caller
            && m["author_user"].as_str() == ctx.user_id.as_deref())
        .then_some(m)
    }

    pub(super) fn answer(input: &str, ctx: &Invocation) -> Option<String> {
        if !ctx.explicit_reply
            || ctx.shared_reply
            || ctx.addressed_agent.as_deref() != Some(GTM)
            || ctx.conversation.is_none()
            || ctx.user_id.is_none()
            || ctx.run_id.is_empty()
        {
            return None;
        }
        let envelope: Value = serde_json::from_str(input).ok()?;
        let current = envelope["current"].as_str()?;
        let question = intent(current)?;
        let (latest, history) = envelope["history"].as_array()?.split_last()?;
        let incoming = user(latest, ctx)?;
        if incoming["run_id"] != ctx.run_id || incoming["content"] != current {
            return None;
        }
        let mut past = history;
        // A topic change, correction, failed exchange or partial history ends the chain.
        // Assistant prose is never evidence of a price or qualification.
        loop {
            let (reply, rest) = past.split_last()?;
            let msg = &reply["message"];
            if reply["kind"] != "message" || msg["author"] != GTM || !msg["author_user"].is_null() {
                return None;
            }
            let id = msg["run_id"].as_str()?;
            let (prev, rest) = rest.split_last()?;
            if prev["kind"] == "tool" {
                if prev["agent"] != GTM
                    || prev["run_id"] != id
                    || user(rest.last()?, ctx)?["run_id"] != id
                {
                    return None;
                }
                let exchange = &prev["exchange"];
                if exchange["tool"] != QUALIFY_LEAD || !exchange["error"].is_null() {
                    return None;
                }
                let lead: LeadInput = serde_json::from_value(exchange["arguments"].clone()).ok()?;
                let result = &exchange["result"];
                if lead.seats == 0
                    || lead.company.trim().is_empty()
                    || result["company"] != lead.company
                {
                    return None;
                }
                let qualified = result["qualified"].as_bool()?;
                let estimate = result["estimated_monthly_usd"].as_u64()?;
                let company = lead.company;
                let seats = lead.seats;
                let budget = lead.monthly_budget_usd;
                let response = match question {
                Intent::Change => "Which details should I reassess? Please confirm the company, seat count and monthly budget in USD together so I can check the revised lead.".into(),
                Intent::Next if qualified => format!(
                    "Internal demo agenda for {company}\n\
                     1. Confirm the use cases for {seats} seats.\n\
                     2. Walk through a representative workflow and rollout plan.\n\
                     3. Review the illustrative USD {estimate} monthly estimate against the USD {budget} monthly budget.\n\
                     4. Agree on pilot owners, success criteria and timing."
                ),
                Intent::Next => format!(
                    "Internal review for {company}: confirm the team size of {seats} seats and the monthly USD {budget} budget. \
                     The last assessment did not qualify this lead. Review the illustrative USD {estimate} monthly estimate before planning a demo."
                ),
                Intent::Recap => format!(
                    "The last assessment for {company} was {}. It used {seats} seats and a monthly budget of USD {budget}. \
                     The illustrative estimate was USD {estimate} per month.",
                    if qualified {"qualified"} else {"not qualified"}
                ),
            };
                return Some(response);
            }
            let earlier = user(prev, ctx)?;
            if earlier["run_id"] != id
                || !matches!(
                    intent(earlier["content"].as_str()?),
                    Some(Intent::Next | Intent::Recap)
                )
            {
                return None;
            }
            past = rest;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn no_assessment_from_untrusted_or_incomplete_history() {
            let ctx = Invocation {
                explicit_reply: true,
                addressed_agent: Some(GTM.into()),
                conversation: Some("thread".into()),
                caller: "caller".into(),
                user_id: Some("u".into()),
                run_id: "new".into(),
                ..Default::default()
            };
            let user = |run: &str, text: &str| json!({"kind":"message","message":{"author":"caller","author_user":"u","target":GTM,"run_id":run,"content":text}});
            let envelope = json!({"current":"Yes please","history":[
                user("old","Qualify Northwind: 12 seats and USD 600 monthly budget"),
                {"kind":"tool","agent":GTM,"run_id":"old","exchange":{"tool":QUALIFY_LEAD,"arguments":{"company":"Northwind","seats":12,"monthly_budget_usd":600},"result":{"company":"Northwind","qualified":true,"estimated_monthly_usd":300}}},
                {"kind":"message","message":{"author":GTM,"run_id":"old","content":"Unverified USD 9999"}},
                user("new","Yes please")
            ]});
            let draft = answer(&envelope.to_string(), &ctx).unwrap();
            assert!(draft.contains("300") && !draft.contains("9999"));
            for (path, value) in [
                ("/history/1/exchange/result", Value::Null),
                ("/history/1/exchange/result/company", json!("Different")),
                ("/history/1/exchange/arguments", Value::Null),
                ("/history/1/run_id", json!("unrelated")),
                ("/history/0/message/author_user", json!("other")),
                ("/history/3/message/run_id", json!("old")),
                ("/history/1/exchange/tool", json!("other")),
            ] {
                let mut bad = envelope.clone();
                *bad.pointer_mut(path).unwrap() = value;
                assert!(answer(&bad.to_string(), &ctx).is_none());
            }
            let mut failed = envelope.clone();
            failed["history"][1]["exchange"]["error"] = json!("failed");
            assert!(answer(&failed.to_string(), &ctx).is_none());
            assert!(
                answer(
                    &envelope.to_string(),
                    &Invocation {
                        shared_reply: true,
                        ..ctx
                    }
                )
                .is_none()
            );
        }
    }
}
