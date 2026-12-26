use super::demo_follow_up::FOLLOW_UP;
use crate::agent360_src::steps::graph::{graph, step};
use crate::{
    agent360_src::{steps::internal_draft::draft, tools::LeadInput},
    constants::{DEMO_OWNER, GTM, QUALIFY_LEAD},
};
use agent360_sdk::{ComponentCall, Effect, Input, tasks::CallTask};
use agent360_sdk::{Contract, Graph, Transition, TypedTask};
use serde_json::Value;
use std::sync::Arc;
pub(crate) fn previous(approval: bool) -> Graph {
    compose(approval, true)
}
pub(crate) fn workflow(approval: bool) -> Graph {
    compose(approval, false)
}
fn compose(approval: bool, legacy: bool) -> Graph {
    let mut agent = step(
        "sales-review",
        CallTask(ComponentCall::Agent { key: GTM.into() }),
        Transition::Next("demo-plan".into()),
    );
    agent.reviewer = approval.then(|| DEMO_OWNER.into());
    agent.effect = Effect::Idempotent;
    let mut brief = step(
        "prepare-brief",
        TypedTask::new(|lead: LeadInput| {
            Ok(format!(
                "Qualify {}: {} seats and USD {} monthly budget.",
                lead.company, lead.seats, lead.monthly_budget_usd
            ))
        }),
        Transition::Next(agent.id.clone()),
    );
    brief.input = Input::Root;
    if !legacy {
        agent = agent360_sdk::Callable::<String, String>::agent(GTM)
            .disable_tool(QUALIFY_LEAD)
            .node("sales-review", agent.next, Effect::Idempotent);
        agent.reviewer = approval.then(|| DEMO_OWNER.into());
        brief = step(
            "prepare-brief",
            TypedTask::new(|result: crate::agent360_src::tools::Qualification| {
                serde_json::to_string(&result)
                    .map_err(|_| agent360_sdk::Error("invalid assessment".into()))
            }),
            Transition::Next(agent.id.clone()),
        );
    }
    let mut plan = step(
        "demo-plan",
        CallTask(ComponentCall::Workflow {
            key: FOLLOW_UP.into(),
        }),
        Transition::End,
    );
    plan.effect = Effect::Idempotent;
    let mut flow = graph(
        "lead-intake",
        Contract::typed::<LeadInput>(),
        vec![
            step(
                "qualify-lead",
                CallTask(if legacy {
                    ComponentCall::Tool {
                        key: QUALIFY_LEAD.into(),
                    }
                } else {
                    ComponentCall::Workflow {
                        key: super::qualify_lead::ID.into(),
                    }
                }),
                Transition::Route {
                    allowed: vec![brief.id.clone(), "nurture".into()],
                    select: Arc::new(|out| {
                        Ok(Some(
                            if out["qualified"] == true {
                                "prepare-brief"
                            } else {
                                "nurture"
                            }
                            .into(),
                        ))
                    }),
                },
            ),
            brief,
            agent,
            plan,
            step(
                "nurture",
                TypedTask::new(|assessment: Value| {
                    Ok(format!(
                        "Review budget for {}. Estimated monthly cost: USD {}.",
                        assessment["company"], assessment["estimated_monthly_usd"]
                    ))
                }),
                Transition::Next("internal-draft".into()),
            ),
            draft(),
        ],
    );
    if !legacy {
        flow.version = "2".into();
        flow.nodes.get_mut("qualify-lead").unwrap().effect = Effect::Idempotent;
    }
    flow
}
