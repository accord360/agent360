use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "gtm-webhook")]
pub(crate) fn gtm_webhook() -> WorkflowTrigger {
    builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)
}

#[test]
fn configured_trigger_has_no_implicit_destination() {
    let trigger = gtm_webhook();
    assert_eq!(trigger.kind(), builtins::WEBHOOK);
    assert_eq!(trigger.schedule_expression(), None);
    assert_eq!(gtm_webhook::TRIGGER_ID, "gtm-webhook");
}
