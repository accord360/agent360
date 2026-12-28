use crate::agent360_src::settings::constants::HR_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming HR question before the configured generation step.
#[agent360_sdk::step(name = HR_FLOW)]
pub(crate) fn validate_message(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank HR question is required".into()));
    }
    Ok(input)
}

use agent360_sdk::{Effect, WorkflowBuilder};

#[agent360_sdk::workflow(name = HR_FLOW)]
pub(crate) fn hr_flow() -> agent360_sdk::Workflow<String, agent360_sdk::messaging::Reply> {
    agent360_sdk::Workflow::deferred(|b| {
        WorkflowBuilder::new(HR_FLOW)
            .version("4")
            .start(agent360_sdk::builtins::START)
            .then(validate_message::step(Effect::Pure))
            .then(b.call_agent::<String, String>(crate::agent360_src::settings::constants::HR)?)
            .then(b.reply()?.text("reply"))
            .max_steps(8)
            .end(agent360_sdk::builtins::END)
    })
}
