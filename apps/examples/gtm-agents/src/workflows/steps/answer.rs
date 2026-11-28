use crate::constants::ANSWER_STEP;
use agent360_sdk::{Result, StepContext};

/// Ask the agent explicitly selected by this step's registration.
#[agent360_sdk::step(name = ANSWER_STEP)]
pub(crate) fn answer(input: String, context: &StepContext<'_>) -> Result<String> {
    context.call(0, input)
}
