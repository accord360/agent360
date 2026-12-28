use crate::agent360_src::settings::constants::GTM_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming gtm request before the configured generation step.
#[agent360_sdk::step(name = GTM_FLOW)]
pub(crate) fn validate_message(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank gtm request is required".into()));
    }
    Ok(input)
}

use agent360_sdk::{Effect, WorkflowBuilder};

#[agent360_sdk::workflow(name = GTM_FLOW)]
pub(crate) fn gtm_flow() -> agent360_sdk::Workflow<String, agent360_sdk::messaging::Reply> {
    agent360_sdk::Workflow::deferred(|b| {
        WorkflowBuilder::new(GTM_FLOW)
            .version("4")
            .start(agent360_sdk::builtins::START)
            .then(validate_message::step(Effect::Pure))
            .then(
                b.call_agent::<String, String>(crate::agent360_src::settings::constants::GTM)?
                    .review_if(
                        b.review_required(),
                        crate::agent360_src::settings::constants::DEMO_OWNER,
                    ),
            )
            .then(b.reply()?.text("reply"))
            .max_steps(8)
            .end(agent360_sdk::builtins::END)
    })
}
