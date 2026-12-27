use crate::agent360_src::settings::constants::{FIXTURE_MEMBER, FIXTURE_WORKSPACE, SLACK};
use agent360_sdk::slack::SlackDelivery;
use agent360_sdk::{Application, VerifiedCaller};
use agent360_sdk::{Error, Result, RunStore};
use std::{collections::BTreeSet, sync::Mutex};

pub(crate) fn bind_fixture<S: RunStore>(
    app: &Application<'_, S>,
    caller: &VerifiedCaller,
) -> Result<()> {
    app.bind_surface_user(caller, SLACK, FIXTURE_WORKSPACE, FIXTURE_MEMBER)?;
    Ok(())
}

#[derive(Default)]
pub(crate) struct OfflineDelivery(Mutex<BTreeSet<String>>);
impl SlackDelivery for OfflineDelivery {
    fn deliver(
        &self,
        channel: &str,
        thread: &str,
        content: &serde_json::Value,
        key: &str,
    ) -> Result<()> {
        if self
            .0
            .lock()
            .map_err(|_| Error("delivery lock".into()))?
            .insert(key.into())
        {
            let _ = (channel, thread, content);
            println!("Mock Slack reply accepted by the local fixture sink");
        }
        Ok(())
    }
}
