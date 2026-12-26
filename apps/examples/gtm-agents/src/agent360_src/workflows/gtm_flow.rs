use crate::agent360_src::steps;
use crate::constants::GTM_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming gtm request before the configured generation step.
#[agent360_sdk::workflow(name = GTM_FLOW)]
pub(crate) fn gtm_flow(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank gtm request is required".into()));
    }
    Ok(input)
}

use agent360_sdk::{Effect, Graph, WorkflowBuilder};

pub(crate) fn workflow(approval: bool, reply: agent360_sdk::builtins::Reply) -> Result<Graph> {
    WorkflowBuilder::new(GTM_FLOW)
        .version("3")
        .then(gtm_flow::step(Effect::Pure))
        .then(
            steps::generate_response(crate::constants::GTM)
                .review_if(approval, crate::constants::DEMO_OWNER),
        )
        .then(reply.text("reply"))
        .max_steps(8)
        .build()
}

pub(crate) fn generate(approval: bool) -> Result<Graph> {
    WorkflowBuilder::new(GTM_FLOW)
        .version("3-generation")
        .then(gtm_flow::step(Effect::Pure))
        .then(
            steps::generate_response(crate::constants::GTM)
                .review_if(approval, crate::constants::DEMO_OWNER),
        )
        .max_steps(8)
        .build()
}

pub(crate) fn previous(approval: bool) -> Result<Graph> {
    WorkflowBuilder::new(GTM_FLOW)
        .version("2")
        .then(gtm_flow::step(Effect::Pure))
        .then(
            steps::legacy_answer(crate::constants::GTM)
                .review_if(approval, crate::constants::DEMO_OWNER),
        )
        .max_steps(8)
        .build()
}
