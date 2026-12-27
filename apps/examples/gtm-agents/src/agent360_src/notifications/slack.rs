//! Explicit test notification webhook. No recurring live schedule or model call.
use crate::agent360_src::settings::constants::{DEMO_OWNER, GTM, SLACK};
use agent360_sdk::authoring::NotificationRoute;

#[agent360_sdk::notification(name = "slack-notifications")]
pub(crate) fn slack_notifications() -> NotificationRoute {
    NotificationRoute::new(GTM, SLACK)
        .trigger("notification-test")
        .allow_sender(DEMO_OWNER)
        .limit(16)
}

#[test]
fn selected_webhook_only_accepts_a_bounded_private_group() {
    let route = slack_notifications();
    assert_eq!(route.trigger_name(), "notification-test");
    assert_eq!(route.recipient_limit(), 16);
    assert_eq!(route.target(), (GTM, SLACK));
}
