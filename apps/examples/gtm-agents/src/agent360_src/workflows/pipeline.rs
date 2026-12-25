//! Explicitly invoked examples. No workflow schedules or sends outreach.
use crate::{
    agent360_src::tools::LeadInput,
    constants::{DEMO_OWNER, GTM, QUALIFY_LEAD},
};
use agent360_sdk::{
    ComponentCall, Contract, Effect, Graph, GraphTask, Input, LaunchConfig, Node, Transition,
    TypedTask, tasks::CallTask,
};
use serde_json::Value;
use std::sync::Arc;

const PIPELINE: &str = "lead-intake";
const FOLLOW_UP: &str = "demo-follow-up";

pub(super) fn step(id: &str, task: impl GraphTask + 'static, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(task),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Pure,
        reviewer: None,
    }
}
pub(super) fn graph(name: &str, input: Contract, steps: Vec<Node>) -> (String, Graph) {
    (
        name.into(),
        Graph {
            id: name.into(),
            version: "1".into(),
            start: steps[0].id.clone(),
            input,
            output: Contract::typed::<String>(),
            max_steps: 8,
            nodes: steps.into_iter().map(|s| (s.id.clone(), s)).collect(),
        },
    )
}
fn draft() -> Node {
    step(
        "internal-draft",
        agent360_sdk::StepDefinition::new(
            "internal-draft",
            agent360_sdk::TypedIsolatedStep(
                agent360_sdk::IsolatedStep(|input| {
                    let body = input
                        .as_str()
                        .filter(|s| !s.trim().is_empty() && s.len() <= 8192)
                        .ok_or_else(|| {
                            agent360_sdk::Error("expected nonempty draft text".into())
                        })?;
                    Ok(Value::String(format!("Internal draft · {body}")))
                }),
                Contract::typed::<String>(),
                Contract::typed::<String>(),
            ),
        ),
        Transition::End,
    )
}
pub(crate) fn register(config: &mut LaunchConfig, approval: bool) {
    // A separate, untriggered workflow maps an ordered list of reviews through the existing child.
    let (key, mut batch) = graph(
        "batch-follow-up",
        Contract::typed::<Vec<String>>(),
        vec![
            step(
                "reviews",
                TypedTask::new(|reviews: Vec<String>| Ok(reviews)),
                agent360_sdk::ForEach::list("plan-review", "collect-plans")
                    .parallel(3)
                    .collect_errors()
                    .into(),
            ),
            step(
                "plan-review",
                CallTask(ComponentCall::Workflow {
                    key: FOLLOW_UP.into(),
                }),
                Transition::Next("collect-plans".into()),
            ),
            step(
                "collect-plans",
                TypedTask::new(|plans: Vec<Value>| Ok(plans)),
                Transition::End,
            ),
        ],
    );
    batch.output = Contract::typed::<Vec<Value>>();
    batch.max_steps = 66;
    config.workflows.push((key, batch));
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
    let mut plan = step(
        "demo-plan",
        CallTask(ComponentCall::Workflow {
            key: FOLLOW_UP.into(),
        }),
        Transition::End,
    );
    plan.effect = Effect::Idempotent;
    let merge = || Transition::Next("assemble".into());
    let follow_up = vec![
        step(
            "sales-context",
            TypedTask::new(|review: String| Ok(review)),
            Transition::Parallel {
                branches: std::collections::BTreeMap::from([
                    ("Agenda".into(), "demo-agenda".into()),
                    ("Discovery".into(), "discovery-questions".into()),
                ]),
                join: "assemble".into(),
            },
        ),
        step(
            "demo-agenda",
            TypedTask::new(|review: String| {
                Ok(format!(
                    "Demo agenda: confirm goals, walk through pricing, agree on next steps. Sales review: {review}"
                ))
            }),
            merge(),
        ),
        step(
            "discovery-questions",
            TypedTask::new(|_: String| {
                Ok("Who owns the evaluation? What is the rollout timeline?".to_string())
            }),
            merge(),
        ),
        step(
            "assemble",
            TypedTask::new(|parts: std::collections::BTreeMap<String, String>| {
                Ok(parts.into_values().collect::<Vec<_>>().join("\n"))
            }),
            Transition::Next("internal-draft".into()),
        ),
        draft(),
    ];
    config
        .workflows
        .push(graph(FOLLOW_UP, Contract::typed::<String>(), follow_up));
    config.workflows.push(graph(
        PIPELINE,
        Contract::typed::<LeadInput>(),
        vec![
            step(
                "qualify-lead",
                CallTask(ComponentCall::Tool {
                    key: QUALIFY_LEAD.into(),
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
    ));
}
