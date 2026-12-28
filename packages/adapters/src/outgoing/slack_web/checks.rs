//! Short-lived observations for user-initiated DMs. Never store conversation contents.
use crate::slack::SlackMessage;
use agent360_core::{Error, Result};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const LIFETIME: Duration = Duration::from_secs(300);
const LIMIT: usize = 64;
const PREFIX: &str = "Please reply with OK for this Agent360 test ";

// Slack may wrap a pasted prompt in inline code or a fenced code block.
// Compare the entire prompt line. A bare OK or the random ID alone never matches.
fn prompt_id(text: &str) -> Option<&str> {
    let mut found = None;
    for line in text.lines() {
        let plain = line.trim().trim_matches('`').trim();
        let Some(id) = plain.strip_prefix(PREFIX) else {
            continue;
        };
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        if found.is_some_and(|previous| previous != id) {
            return None;
        }
        found = Some(id);
    }
    found
}

#[derive(Default)]
pub(super) struct Checks(Mutex<Vec<Check>>);

struct Check {
    owner: String,
    agent: String,
    id: String,
    started: Instant,
    event: Option<String>,
    status: &'static str,
}

impl Checks {
    pub(super) fn start(&self, owner: &str, agent: &str) -> Result<(String, String)> {
        let fail = || Error("Slack DM check unavailable".into());
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| fail())?;
        let id = format!("{:032x}", u128::from_be_bytes(random));
        let mut list = self.0.lock().map_err(|_| fail())?;
        list.retain(|c| c.started.elapsed() < LIFETIME && (c.owner != owner || c.agent != agent));
        if list.len() >= LIMIT {
            return Err(fail());
        }
        list.push(Check {
            owner: owner.into(),
            agent: agent.into(),
            id: id.clone(),
            started: Instant::now(),
            event: None,
            status: "waiting",
        });
        Ok((format!("{PREFIX}{id}"), id))
    }

    pub(super) fn status(&self, owner: &str, agent: &str, id: &str) -> &'static str {
        let Ok(mut list) = self.0.lock() else {
            return "expired";
        };
        list.retain(|c| c.started.elapsed() < LIFETIME);
        list.iter()
            .find(|c| c.owner == owner && c.agent == agent && c.id == id)
            .map_or("expired", |c| c.status)
    }

    pub(super) fn observe(&self, message: &SlackMessage, status: &'static str) {
        if !message.channel.starts_with('D') {
            return;
        }
        let Some(id) = message.content.as_str().and_then(prompt_id) else {
            return;
        };
        let Ok(mut list) = self.0.lock() else { return };
        let Some(check) = list
            .iter_mut()
            .find(|c| c.started.elapsed() < LIFETIME && c.id == id && c.agent == message.agent)
        else {
            return;
        };
        // Pin the first verified DM. A delayed retry of the same event may
        // recover from admission errors but cannot rewind work already in progress.
        if check.event.is_none() && status == "verifying_member" {
            check.event = Some(message.event_id.clone());
        }
        if check.event.as_deref() != Some(message.event_id.as_str()) || check.status == "delivered"
        {
            return;
        }
        let admitting = matches!(
            check.status,
            "waiting"
                | "verifying_member"
                | "unlinked"
                | "identity_unavailable"
                | "rejected"
                | "queue_unavailable"
        );
        match status {
            "verifying_member" if check.status != "waiting" => return,
            "unlinked" | "identity_unavailable" | "rejected" | "queue_unavailable" | "received"
                if !admitting =>
            {
                return;
            }
            "no_reply" if check.status == "unconfirmed" => return,
            _ => {}
        }
        check.status = status;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompts_survive_slack_code_formatting() {
        let id = "1234567890abcdef1234567890abcdef";
        let text = format!("{PREFIX}{id}");
        for value in [
            text.clone(),
            format!("  `{text}`  "),
            format!("```{text}```"),
            format!("OK\n```\n{text}\n```\n{text}"),
        ] {
            assert_eq!(prompt_id(&value), Some(id));
        }
        for value in [
            "OK",
            id,
            &format!("{text} extra"),
            &format!("quoted {text}"),
        ] {
            assert!(prompt_id(value).is_none());
        }
        assert!(prompt_id(&format!("{text}\n{PREFIX}{}", "0".repeat(32))).is_none());
    }

    #[test]
    fn only_the_first_matching_dm_can_confirm_a_reply() -> Result<()> {
        let checks = Checks::default();
        let (prompt, id) = checks.start("editor", "sales")?;
        let mut dm = SlackMessage {
            team: "team".into(),
            agent: "sales".into(),
            channel: "C123".into(),
            thread: "t".into(),
            message_ts: None,
            external_user: "U123".into(),
            event_id: "event".into(),
            content: prompt.into(),
        };
        let read = || checks.status("editor", "sales", &id);
        assert_eq!(checks.status("other", "sales", &id), "expired");
        assert_eq!(checks.status("editor", "hr", &id), "expired");
        checks.observe(&dm, "verifying_member");
        assert_eq!(read(), "waiting");
        dm.channel = "D123".into();
        checks.observe(&dm, "delivered");
        assert_eq!(read(), "waiting");
        checks.observe(&dm, "verifying_member");
        assert_eq!(read(), "verifying_member");
        checks.observe(&dm, "unlinked");
        assert_eq!(read(), "unlinked");
        checks.observe(&dm, "verifying_member");
        assert_eq!(read(), "unlinked");
        checks.observe(&dm, "received");
        checks.observe(&dm, "rejected");
        dm.event_id = "other".into();
        checks.observe(&dm, "delivered");
        assert_eq!(read(), "received");
        dm.event_id = "event".into();
        checks.observe(&dm, "unconfirmed");
        assert_eq!(read(), "unconfirmed");
        checks.observe(&dm, "delivered");
        checks.observe(&dm, "no_reply");
        checks.observe(&dm, "verifying_member");
        checks.observe(&dm, "received");
        assert_eq!(read(), "delivered");
        checks.start("editor", "sales")?;
        assert_eq!(read(), "expired");
        Ok(())
    }
}
