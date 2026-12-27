use agent360_sdk::{WorkflowTrigger, builtins};

#[agent360_sdk::trigger(name = "lead-import")]
pub(crate) fn lead_import() -> WorkflowTrigger {
    builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)
}

#[test]
fn configured_trigger_has_no_implicit_destination() {
    let trigger = lead_import();
    assert_eq!(trigger.kind(), builtins::WEBHOOK);
    assert_eq!(trigger.schedule_expression(), None);
    assert_eq!(lead_import::TRIGGER_ID, "lead-import");
}
