use crate::constants::ANSWER_STEP;
use agent360_sdk::{Effect, MessageAgent, TypedStep};

pub(crate) fn answer(agent: &MessageAgent<'_>) -> TypedStep<String, String> {
    TypedStep::agent(ANSWER_STEP, agent.registration(), Effect::Pure).definition(ANSWER_STEP)
}
