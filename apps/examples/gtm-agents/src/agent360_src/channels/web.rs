use crate::agent360_src::settings::constants::WEB;
use agent360_sdk::AgentChannel;

#[agent360_sdk::channel(name = WEB)]
pub(crate) fn web() -> AgentChannel {
    AgentChannel::web()
}

#[test]
fn channel_owns_inbound_event() {
    assert_eq!(web().inbound_event(), None);
}
