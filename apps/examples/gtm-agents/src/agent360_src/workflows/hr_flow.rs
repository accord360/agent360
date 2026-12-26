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

use agent360_sdk::{Effect, Graph, WorkflowBuilder};

pub(crate) fn workflow(reply: agent360_sdk::builtins::Reply) -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("3")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::generate_response(crate::constants::HR))
        .then(reply.text("reply"))
        .max_steps(8)
        .build()
}

pub(crate) fn generate() -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("3-generation")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::generate_response(crate::constants::HR))
        .max_steps(8)
        .build()
}

pub(crate) fn previous() -> Result<Graph> {
    WorkflowBuilder::new(HR_FLOW)
        .version("2")
        .then(hr_flow::step(Effect::Pure))
        .then(steps::legacy_answer(crate::constants::HR))
        .max_steps(8)
        .build()
}
