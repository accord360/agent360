use crate::agent360_src::integrations::drafts::count_draft;
use crate::agent360_src::memory::gtm_memory::gtm_memory;
use crate::agent360_src::processors::{lead_qualification::lead_qualification, verified_follow_up};
use crate::agent360_src::tools::plan_agent360_pilot::plan_agent360_pilot;
use crate::agent360_src::tools::qualify_lead::{LeadInput, Qualification, qualify_lead};
use crate::agent360_src::workspaces::draft_files::{COUNT, DRAFT_FILES, DRAFT_MOUNT};
use crate::{agent360_src::settings::agents::defaults, agent360_src::settings::constants::*};
use agent360_sdk::mounted::Files;
use agent360_sdk::{AgentContext, AgentRequest};
use agent360_sdk::{LlmAgent, Result, project_source};

#[agent360_sdk::agent(name = GTM)]
pub(crate) fn gtm() -> Result<LlmAgent> {
    let agent = LlmAgent::new("GTM Bot")
        .instructions(project_source!("agents/prompts/gtm.md"))
        .model_profile("flash-lite")
        .approve_profile("flash")
        .settings(defaults()?)
        .test_model()
        .bind_memory(gtm_memory::definition()?)
        .channels([WEB, SLACK])
        .description(
            "Helps engineering teams evaluate Agent360, plan a pilot and draft follow-ups.",
        )
        .inspect_tool_history(inspect_history)
        .tools([
            plan_agent360_pilot::attachment(),
            qualify_lead::attachment(),
        ])
        .processors([lead_qualification::attachment()?])
        .continuation(
            "verified-follow-up",
            project_source!("processors/verified_follow_up.rs"),
            QUALIFY_LEAD,
        )
        .uses("policy", "replies")
        .workspace(DRAFT_FILES, |r| {
            r.mount(DRAFT_MOUNT)
                .files([Files::Read, Files::ProposeWrite])
                .command(COUNT)
        })
        .workspace_command(
            "/word-count ",
            |draft, ctx, workspace| {
                ctx.invocation.check_control()?;
                count_draft(&draft, workspace.filesystem(), workspace.sandbox()?)
            },
            |message, ctx| respond(ctx.request(message)?, ctx),
        )
        .on_message(GTM_FLOW);
    #[cfg(feature = "code-mode")]
    let agent = agent.tools([
        agent360_sdk::CodeMode::new("qualify_batch", [QUALIFY_LEAD], 8)?
            .attachment(project_source!("agents/gtm.rs")),
    ]);
    Ok(agent)
}

// No arbitrary provider values, credentials or free-form company data.
fn inspect_history(
    tool: &str,
    value: &serde_json::Value,
    output: bool,
) -> Option<serde_json::Value> {
    use serde_json::json;
    let company = || {
        value["company"]
            .as_str()
            .filter(|name| matches!(*name, "Northwind Demo" | "Contoso Demo"))
            .unwrap_or("[redacted]")
    };
    match (tool, output) {
        (QUALIFY_LEAD, false) => Some(json!({
            "company":company(), "seats":value["seats"].as_u64()?,
            "monthly_budget_usd":value["monthly_budget_usd"].as_u64()?
        })),
        (QUALIFY_LEAD, true) => Some(json!({
            "company":company(),"qualified":value["qualified"].as_bool()?,
            "estimated_monthly_usd":value["estimated_monthly_usd"].as_u64()?,
            "next_step":value["next_step"].as_str().filter(|s|matches!(*s,"Prepare an internal demo agenda"|"Review team size and budget"))
        })),
        ("plan_agent360_pilot", false) => {
            let input: crate::agent360_src::tools::plan_agent360_pilot::PilotInput =
                serde_json::from_value(value.clone()).ok()?;
            serde_json::to_value(input).ok()
        }
        ("plan_agent360_pilot", true) => Some(json!({
            "fit":value["fit"].as_str().filter(|s|matches!(*s,"blocked"|"discovery"|"explore"|"pilot"))?,
            "experiment_recorded":value["experiment"].is_string(),"pass_if_recorded":value["pass_if"].is_string()
        })),
        _ => None,
    }
}

fn respond(request: AgentRequest<Qualification>, context: &AgentContext<'_>) -> Result<String> {
    let input = match request {
        AgentRequest::Review(verified) => {
            return Ok(format!(
                "Verified GTM qualification: {}",
                serde_json::json!(verified.into_inner())
            ));
        }
        AgentRequest::Message(text) => text,
    };
    if let Some(raw) = input.strip_prefix("/qualify-json ") {
        let lead: LeadInput = serde_json::from_str(raw).map_err(|_| {
            agent360_sdk::Error(
                "Expected one lead with company, seats and monthly_budget_usd".into(),
            )
        })?;
        let result: Qualification = context.project().tool(QUALIFY_LEAD)?.call(lead)?;
        return serde_json::to_string(&result)
            .map_err(|_| agent360_sdk::Error("invalid qualification".into()));
    }
    #[cfg(feature = "code-mode")]
    if let Some(raw) = input.strip_prefix("/qualify-batch ") {
        let invalid = || agent360_sdk::Error("Expected one to eight complete leads".into());
        if raw.len() > 8192 {
            return Err(invalid());
        }
        let leads: Vec<LeadInput> = serde_json::from_str(raw).map_err(|_| invalid())?;
        if !(1..=8).contains(&leads.len())
            || leads
                .iter()
                .any(|lead| lead.company.trim().is_empty() || lead.seats == 0)
        {
            return Err(invalid());
        }
        let mut code = String::new();
        let mut names = Vec::new();
        for (i, lead) in leads.iter().enumerate() {
            let name = format!("lead{i}");
            let args = serde_json::to_string(lead).map_err(|_| invalid())?;
            code.push_str(&format!(
                "const {name} = await tools.{QUALIFY_LEAD}({args});"
            ));
            names.push(name);
        }
        code.push_str(&format!("return [{}];", names.join(",")));
        let results: Vec<Qualification> = context
            .project()
            .tool("qualify_batch")?
            .call(serde_json::json!({"code":code}))?;
        return serde_json::to_string(&results).map_err(|_| invalid());
    }
    if let Some(answer) = verified_follow_up::answer(&input, context.invocation) {
        context.invocation.check_control()?;
        return agent360_sdk::observe(agent360_sdk::telemetry::operation::POLICY, || Ok(answer));
    }
    context.complete(&input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::integrations::inspection::project;
    use agent360_sdk::ModelBinding;
    #[test]
    fn typed_qualification_and_batch_scope() -> Result<()> {
        use agent360_sdk::Executor;
        let p = project(&ModelBinding::Fixture, false)?;
        let host = p.host()?;
        let agent = p.agent(GTM)?.bind(host.application())?;
        let lead = serde_json::json!({"company":"Example","seats":12,"monthly_budget_usd":400});
        let answer = agent.execute(&format!("/qualify-json {lead}"))?;
        let typed: Qualification = serde_json::from_str(&answer).unwrap();
        assert_eq!(typed.estimated_monthly_usd, 300);
        assert_eq!(p.tool("qualify_batch").is_ok(), cfg!(feature = "code-mode"));
        #[cfg(feature = "code-mode")]
        {
            let answer = agent.execute(&format!("/qualify-batch [{lead},{lead}]"))?;
            let results: Vec<Qualification> = serde_json::from_str(&answer).unwrap();
            assert_eq!(results.len(), 2);
            assert!(results.iter().all(|q| q.qualified));
            assert!(agent.execute("/qualify-batch [{}]").is_err());
        }
        Ok(())
    }
    #[test]
    fn gtm_owns_prompt_memory_and_channels() -> Result<()> {
        let p = project(&ModelBinding::Fixture, false)?;
        let a = p.agent(GTM)?;
        let agent = a.definition();
        assert_eq!(
            agent.instructions,
            include_str!("prompts/gtm.md").trim_end()
        );
        assert_eq!(agent.policy.surfaces, [WEB.into(), SLACK.into()].into());
        assert_eq!(agent.max_model_calls, defaults()?.calls(GTM)?);
        assert_eq!(agent.policy.short_term_messages, 8);
        assert!(agent.policy.long_term.is_none());
        let sources = p.source_index()?;
        assert_eq!(
            sources.components["agent/gtm"],
            ["src/agent360_src/agents/gtm.rs"]
        );
        assert_eq!(
            sources.references["memory/gtm"],
            ["memory-policy/gtm-memory"]
        );
        assert!(sources.references["agent/gtm"].contains(&"processor/lead-qualification".into()));
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn studio_only_exposes_reviewed_tool_fields() {
    use serde_json::json;
    let data = json!({"company":"private","credential":"private","seats":8,"monthly_budget_usd":0,"estimated_monthly_usd":200,"qualified":false,"next_step":"private"});
    let args = inspect_history(QUALIFY_LEAD, &data, false).unwrap();
    let result = inspect_history(QUALIFY_LEAD, &data, true).unwrap();
    assert!(!args.to_string().contains("private"));
    assert!(!result.to_string().contains("private"));
    assert_eq!(args["monthly_budget_usd"], 0);
    assert_eq!(result["qualified"], false);
    assert!(inspect_history("unknown", &data, false).is_none());
}
