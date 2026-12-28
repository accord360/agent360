use super::demo_follow_up::FOLLOW_UP;
use crate::{
    agent360_src::settings::constants::{DEMO_OWNER, GTM, QUALIFY_LEAD},
    agent360_src::{
        steps::internal_draft::internal_draft,
        tools::qualify_lead::{LeadInput, Qualification},
    },
};
use agent360_sdk::{Branch, Callable, Effect, Error, Workflow, WorkflowBuilder, map};

#[agent360_sdk::workflow(name = "lead-intake")]
pub(crate) fn lead_intake() -> Workflow<LeadInput, String> {
    Workflow::deferred(|ctx| {
        let assessment = Callable::<LeadInput, Qualification>::tool(QUALIFY_LEAD)
            .as_step("qualify-lead", Effect::Pure);
        let brief = map("prepare-brief", |q: Qualification| {
            serde_json::to_string(&q).map_err(|_| Error("invalid assessment hand-off".into()))
        });
        let review = Callable::<String, String>::agent(GTM)
            .disable_tool(QUALIFY_LEAD)
            .as_step("sales-review", Effect::Reconcile)
            .verified_from::<Qualification>("qualify-lead", QUALIFY_LEAD)
            .review_if(ctx.review_required(), DEMO_OWNER);
        let plan = Callable::<String, String>::workflow(FOLLOW_UP)
            .as_step("demo-plan", Effect::Idempotent);
        let nurture = map("nurture", |q: Qualification| {
            Ok(format!(
                "Review budget for {}. Estimated monthly cost: USD {}.",
                q.company, q.estimated_monthly_usd
            ))
        });
        WorkflowBuilder::new(lead_intake::NAME)
            .version("3")
            .max_steps(8)
            .start(agent360_sdk::builtins::START)
            .then(assessment)
            .conditional_paths(
                ctx,
                |q| q.qualified,
                Branch::from(brief).then(review).then(plan),
                Branch::from(nurture).then(internal_draft::definition().placement(Effect::Pure)),
            )?
            .end(agent360_sdk::builtins::END)
    })
}
