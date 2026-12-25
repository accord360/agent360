use crate::constants::SLACK;
use agent360_sdk::ChatSurface;

pub(crate) fn slack() -> (String, ChatSurface) {
    (SLACK.into(), ChatSurface::Slack)
}
