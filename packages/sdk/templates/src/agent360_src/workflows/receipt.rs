use super::super::steps::format_total::format_total;
use agent360_sdk::prelude::*;

#[workflow(name = "receipt")]
pub fn receipt() -> Workflow<u64, String> {
    Workflow::deferred(|_| {
        WorkflowBuilder::new("receipt")
            .start(builtins::START)
            .then(format_total::definition().placement(Effect::Pure))
            .end(builtins::END)
    })
}

#[test]
fn workflow_is_named() -> Result<()> {
    assert_eq!(receipt::definition()?.name, "receipt");
    Ok(())
}
