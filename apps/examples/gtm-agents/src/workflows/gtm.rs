use crate::constants::GTM_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming gtm request before the configured answer step.
#[agent360_sdk::workflow(name = GTM_FLOW)]
pub(crate) fn gtm_flow(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank gtm request is required".into()));
    }
    Ok(input)
}

use agent360_sdk::{Effect, Graph, MessageAgent, WorkflowBuilder};

pub(crate) fn build(agent: &MessageAgent<'_>, approval: bool) -> Result<Graph> {
    WorkflowBuilder::new(GTM_FLOW)
        .version("2")
        .then(gtm_flow::step(Effect::Pure))
        .then(super::steps::answer(agent).review_if(approval, crate::constants::DEMO_OWNER))
        .max_steps(8)
        .build()
}
