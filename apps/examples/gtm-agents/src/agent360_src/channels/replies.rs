use crate::agent360_src::settings::constants::*;
pub(crate) fn private(live: bool) -> agent360_sdk::ReplyPolicy {
    fn private_slack(agent: &str, surface: &str, thread: &str, _: &str) -> bool {
        agent == GTM
            && surface == SLACK
            && serde_json::from_str::<[String; 3]>(thread)
                .is_ok_and(|[_, channel, _]| channel.starts_with('D'))
    }
    if live {
        private_slack
    } else {
        |agent, surface, thread, user| {
            private_slack(agent, surface, thread, user)
                || (agent == GTM
                    && surface == SLACK
                    && serde_json::from_str::<[String; 3]>(thread).is_ok_and(
                        |[team, channel, _]| team == FIXTURE_WORKSPACE && channel == "demo-channel",
                    ))
        }
    }
}
