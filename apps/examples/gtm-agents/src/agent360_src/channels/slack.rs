use crate::deployment::constants::SLACK;
use agent360_sdk::AgentChannel;

#[agent360_sdk::channel(name = SLACK)]
pub(crate) fn slack() -> AgentChannel {
    AgentChannel::slack().replies(
        "replies",
        agent360_sdk::project_source!("channels/replies.rs"),
        |options: &crate::agent360_src::model_profiles::defaults::Models| {
            super::replies::private(options.live())
        },
    )
}

#[test]
fn channel_owns_inbound_event() {
    assert_eq!(
        slack().inbound_event(),
        Some(agent360_sdk::builtins::SLACK_MESSAGE)
    );
}
