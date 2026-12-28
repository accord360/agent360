//! Read-only continuations of a completed assessment. Match only the outer
//! envelope selected by the host, never JSON embedded in a chat message.
use crate::{
    agent360_src::settings::constants::{GTM, QUALIFY_LEAD},
    agent360_src::tools::qualify_lead::LeadInput,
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

pub(crate) fn answer(input: &str, ctx: &Invocation) -> Option<String> {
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
            // An old live conversation may still contain a seat assessment.
            // Continue only the explicitly labelled offline walkthrough.
            let reply_text = msg["content"]["text"]
                .as_str()
                .or_else(|| msg["content"].as_str())?;
            if !reply_text.starts_with("Offline GTM qualification: ") {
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
        assert!(answer(&envelope.to_string(), &ctx).is_none());
        let mut envelope = envelope;
        envelope["history"][2]["message"]["content"] =
            json!({"text":"Offline GTM qualification: Unverified USD 9999"});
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
