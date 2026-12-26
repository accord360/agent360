use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "notification-test")]
pub(crate) fn notification_test() -> WorkflowTrigger {
    builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)
}

#[test]
fn configured_trigger_has_no_implicit_destination() {
    let trigger = notification_test();
    assert_eq!(trigger.kind(), builtins::WEBHOOK);
    assert_eq!(trigger.schedule_expression(), None);
    assert_eq!(notification_test::TRIGGER_ID, "notification-test");
}
