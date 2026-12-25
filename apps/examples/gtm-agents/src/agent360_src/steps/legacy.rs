use crate::constants::ANSWER_STEP;
use agent360_sdk::{Effect, TypedStep};

pub(crate) fn answer(agent: &str) -> TypedStep<String, String> {
    TypedStep::agent_key(ANSWER_STEP, agent, Effect::Pure).definition(ANSWER_STEP)
}
