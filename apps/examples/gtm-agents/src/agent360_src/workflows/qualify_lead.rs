//! One fixed contract for chat and lead intake.
use crate::agent360_src::tools::{LeadInput, Qualification};
use agent360_sdk::{Callable, Effect, Graph, Result, WorkflowBuilder};

pub(crate) const ID: &str = "qualify-lead";
pub(crate) fn callable() -> Callable<LeadInput, Qualification> {
    Callable::workflow(ID)
}
pub(crate) fn workflow() -> Result<Graph> {
    WorkflowBuilder::new(ID)
        .then(
            Callable::<LeadInput, Qualification>::function("assess-lead")
                .as_step("assess", Effect::Pure),
        )
        .build()
}
