use crate::agent360_src::steps;
use crate::constants::HR_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming HR question before the configured generation step.
#[agent360_sdk::workflow(name = HR_FLOW)]
pub(crate) fn hr_flow(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank HR question is required".into()));
    }
    Ok(input)
}

use agent360_sdk::{Effect, Graph, MessageAgent, WorkflowBuilder};

pub(crate) fn build(agent: &MessageAgent<'_>) -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("3")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::generate_response(agent))
        .then(agent360_sdk::messaging::reply("reply").text())
        .max_steps(8)
        .build()
}

pub(crate) fn generate(agent: &MessageAgent<'_>) -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("3-generation")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::generate_response(agent))
        .max_steps(8)
        .build()
}

pub(crate) fn previous(agent: &MessageAgent<'_>) -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("2")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::legacy_answer(agent))
        .max_steps(8)
        .build()
}
