//! Retired v4 assessment graph. No active route, agent or tool can select it.
use crate::agent360_src::tools::qualify_lead::{LeadInput, Qualification};
use agent360_sdk::{Callable, Effect, Graph, Result, WorkflowBuilder};

pub(crate) const ID: &str = "qualify-lead";
pub(crate) fn callable() -> Callable<LeadInput, Qualification> {
    Callable::workflow(ID)
}
pub(crate) fn workflow() -> Result<Graph> {
    WorkflowBuilder::new(ID)
        .then(
            Callable::<LeadInput, Qualification>::function("assess-lead")
                .as_step("assess", Effect::Pure),
        )
        .build()
}

pub(crate) const FUNCTION: &str = "function/assess-lead";
pub(crate) fn retain_v4(config: &mut agent360_sdk::LaunchConfig, release: &str) -> Result<()> {
    let selected = &mut config.runtime.selected;
    let (name, handler) = crate::agent360_src::tools::qualify_lead::qualify_lead::register();
    let (_, alias) = callable().as_tool(
        &name,
        "Assess team size and budget using example seat pricing.",
    );
    selected.prior_tools.insert((release.into(), name), alias);
    selected
        .prior_tools
        .insert((release.into(), FUNCTION.into()), handler);
    config.recovery.push((release.into(), workflow()?));
    Ok(())
}

pub(crate) fn chat(
    config: &mut agent360_sdk::LaunchConfig,
    releases: [&str; 4],
    approval: bool,
) -> Result<()> {
    use crate::agent360_src::workflows;
    use crate::deployment::constants::*;
    for (agent, flow) in [(GTM, GTM_FLOW), (HR, HR_FLOW)] {
        let selected = config
            .workflows
            .iter()
            .find(|(key, _)| key == flow)
            .ok_or_else(|| agent360_sdk::Error("missing configured chat".into()))?;
        config
            .generation_only
            .push(agent360_sdk::project::generation_only(&selected.1)?);
        let start = || {
            let validate = if agent == GTM {
                workflows::gtm_flow::validate_message::step(Effect::Pure)
            } else {
                workflows::hr_flow::validate_message::step(Effect::Pure)
            };
            WorkflowBuilder::new(flow).then(validate)
        };
        let review = agent == GTM && approval;
        let first = WorkflowBuilder::new(flow)
            .version("2")
            .then(if agent == GTM {
                workflows::gtm_flow::validate_message::step(Effect::Pure)
            } else {
                workflows::hr_flow::validate_message::step(Effect::Pure)
            })
            .then(old_answer(agent).review_if(review, DEMO_OWNER))
            .max_steps(8)
            .build()?;
        config.recovery.push((releases[0].into(), first));
        let generation = || {
            start()
                .then(old_generation(agent).review_if(review, DEMO_OWNER))
                .max_steps(8)
        };
        let mut direct = generation().build()?;
        direct.version = "3-generation".into();
        let mut chat = generation()
            .then(agent360_sdk::builtins::REPLY.text("reply"))
            .build()?;
        chat.version = "3".into();
        for version in &releases[1..] {
            config
                .retired_generation
                .push(((*version).into(), direct.clone()));
            config.recovery.push(((*version).into(), chat.clone()));
        }
    }
    Ok(())
}

/// Rebuild the old range and list plans only for checkpoints predating typed controls.
/// Their serialized For Each decisions have no per-placement item limit.
pub(crate) fn prior_controls(graph: &Graph) -> Result<Graph> {
    use agent360_sdk::{ComponentCall, Contract, ForEach, Transition, tasks::CallTask};
    use serde_json::{Value, json};
    use std::sync::Arc;
    let mut old = graph.clone();
    match graph.id.as_str() {
        "capacity-plan" => {
            use agent360_sdk::map;
            let mut start = map("planning-window", |event: Value| {
                event["scheduled_at"].as_i64().ok_or_else(|| {
                    agent360_sdk::Error("Expected scheduled_at in Unix seconds".into())
                })
            })
            .into_node();
            start.next = ForEach::range(1, 6, 1, "estimate-day", "total-capacity").into();
            let mut body = map("estimate-day", |day: i64| {
                Ok(json!({"day":day,"demo_slots":if day==5 {2} else {4}}))
            })
            .into_node();
            body.input = agent360_sdk::Input::Previous;
            body.next = Transition::Next("total-capacity".into());
            old.nodes.remove("days-remaining");
            old.nodes.insert(start.id.clone(), start);
            old.nodes.insert(body.id.clone(), body);
        }
        "lead-audit" | "batch-follow-up" => {
            let Some(source) = old.nodes.get_mut(&graph.start) else {
                return Err(agent360_sdk::Error("missing list input".into()));
            };
            let Transition::ForEach(plan) = &mut source.next else {
                return Err(agent360_sdk::Error("missing list plan".into()));
            };
            plan.max_items = None;
            if let Some(body) = old.nodes.get_mut("plan-review") {
                body.task = Arc::new(CallTask(ComponentCall::Workflow {
                    key: "demo-follow-up".into(),
                }));
                body.effect = Effect::Pure;
            }
        }
        "discount-review" | "demo-follow-up" => {}
        _ => return Ok(old),
    }
    old.version = "1".into();
    for node in old.nodes.values_mut() {
        if node.id != "internal-draft" {
            node.output = Contract::typed::<Value>()
        }
    }
    old.validate()?;
    Ok(old)
}

/// Reconstruct older placement contracts from the current branch topology.
/// Only v4 recorded an assessment from a child workflow before sales review.
pub(crate) fn prior_intake(current: &Graph, via_child: bool) -> Result<Graph> {
    use crate::deployment::constants::{GTM, QUALIFY_LEAD};
    use agent360_sdk::{ComponentCall, Contract, Input, TypedTask, tasks::CallTask};
    use std::sync::Arc;
    let mut old = current.clone();
    old.version = if via_child { "2" } else { "1" }.into();
    for (id, node) in &mut old.nodes {
        match id.as_str() {
            "qualify-lead" => {
                node.input = Input::Previous;
                node.output = Contract::typed::<serde_json::Value>();
                node.task = Arc::new(CallTask(if via_child {
                    node.effect = Effect::Idempotent;
                    ComponentCall::Workflow { key: ID.into() }
                } else {
                    ComponentCall::Tool {
                        key: QUALIFY_LEAD.into(),
                    }
                }));
            }
            "prepare-brief" => {
                node.output = Contract::typed::<serde_json::Value>();
                if !via_child {
                    node.input = Input::Root;
                    node.task = Arc::new(TypedTask::new(|lead: LeadInput| {
                        Ok(format!(
                            "Qualify {}: {} seats and USD {} monthly budget.",
                            lead.company, lead.seats, lead.monthly_budget_usd
                        ))
                    }));
                }
            }
            "sales-review" => {
                node.effect = Effect::Idempotent;
                if via_child {
                    let target = Callable::<String, String>::agent(GTM)
                        .disable_tool(QUALIFY_LEAD)
                        .as_step(id, Effect::Idempotent);
                    node.task = agent360_sdk::review_step::<Qualification>(
                        target.into_node().task,
                        "qualify-lead",
                        ComponentCall::Workflow { key: ID.into() },
                    );
                } else {
                    node.task = Arc::new(CallTask(ComponentCall::Agent { key: GTM.into() }));
                    node.output = Contract::typed::<serde_json::Value>();
                }
            }
            "demo-plan" => {
                node.task = Arc::new(CallTask(ComponentCall::Workflow {
                    key: "demo-follow-up".into(),
                }));
                node.output = Contract::typed::<serde_json::Value>();
            }
            "nurture" => node.output = Contract::typed::<serde_json::Value>(),
            _ => {}
        }
    }
    old.validate()?;
    Ok(old)
}

use crate::deployment::constants::ANSWER_STEP;
use agent360_sdk::TypedStep;

fn old_answer(agent: &str) -> TypedStep<String, String> {
    TypedStep::agent_key(ANSWER_STEP, agent, Effect::Pure).definition(ANSWER_STEP)
}

// Releases v2–v4 only.
fn old_generation(agent: &str) -> TypedStep<String, String> {
    TypedStep::agent_key("generate-response", agent, Effect::Pure).definition("Generate Response")
}
