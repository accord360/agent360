use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "daily-capacity")]
pub(crate) fn daily_capacity() -> WorkflowTrigger {
    builtins::CRON.schedule("0 0 9 * * *")
}

#[test]
fn configured_trigger_has_no_implicit_destination() {
    let trigger = daily_capacity();
    assert_eq!(trigger.kind(), builtins::CRON);
    assert_eq!(trigger.schedule_expression(), Some("0 0 9 * * *"));
    assert_eq!(daily_capacity::TRIGGER_ID, "daily-capacity");
}
