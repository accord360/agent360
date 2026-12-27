use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "discount-request")]
pub(crate) fn discount_request() -> WorkflowTrigger {
    builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)
}

#[test]
fn configured_trigger_has_no_implicit_destination() {
    let trigger = discount_request();
    assert_eq!(trigger.kind(), builtins::WEBHOOK);
    assert_eq!(trigger.schedule_expression(), None);
    assert_eq!(discount_request::TRIGGER_ID, "discount-request");
}
