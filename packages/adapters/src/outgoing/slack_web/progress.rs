//! Native thinking status, with compatibility for persisted message-mode requests.
use super::*;
use agent360_core::{AgentPhase, AgentProgress, ProgressSink, RunStatus};

#[derive(Serialize, Deserialize)]
struct StatusRecord {
    ts: Option<String>,
    text: String,
    done: bool,
    #[serde(default)]
    answer_id: Option<String>,
    #[serde(default)]
    next_update: u64,
    #[serde(default)]
    native: bool,
}
struct SlackProgress {
    delivery: SlackWebDelivery,
    message: SlackMessage,
}
impl ProgressSink for SlackProgress {
    fn emit(&self, progress: AgentProgress) {
        if let Err(_error) = self.delivery.set_status(
            &self.message,
            &progress.message(),
            matches!(
                progress.phase,
                AgentPhase::Failed | AgentPhase::Cancelled | AgentPhase::DeadlineExceeded
            ),
        ) {
            // Status is observational. A display failure must never retry a tool or fail the agent.
            tracing::warn!("Slack progress update failed; execution continues");
        }
    }
}
impl SlackWebDelivery {
    pub(super) fn clear_status(&self, message: &SlackMessage) -> Result<()> {
        if let Some(saved) = self
            .store
            .load(&self.status_scope(), &Self::status_key(message))?
            && !decode::<StatusRecord>(&saved)?.native
        {
            return self.set_status(message, "Stop requested…", false);
        }
        self.set_status(message, "", true)
    }
    fn status_scope(&self) -> String {
        format!("{}/progress", self.scope)
    }
    fn status_key(message: &SlackMessage) -> String {
        json!([message.event_id, message.channel, message.thread]).to_string()
    }
    pub(super) fn observer(&self, message: &SlackMessage) -> Arc<dyn ProgressSink> {
        Arc::new(SlackProgress {
            delivery: self.clone(),
            message: message.clone(),
        })
    }
    fn set_native_status(
        &self,
        message: &SlackMessage,
        text: &str,
        done: bool,
        saved: Option<VersionedState>,
    ) -> Result<()> {
        let scope = self.status_scope();
        let key = Self::status_key(message);
        let first = saved.is_none();
        let (revision, mut record) = if let Some(saved) = saved {
            (saved.revision, decode::<StatusRecord>(&saved)?)
        } else {
            if done {
                return Ok(());
            }
            let record = StatusRecord {
                ts: None,
                text: String::new(),
                done: false,
                answer_id: None,
                next_update: 0,
                native: true,
            };
            let revision = self
                .store
                .compare_exchange(&scope, &key, None, encode(&record)?)?;
            (revision, record)
        };
        if record.done {
            return Ok(());
        }
        // A delayed cleanup from an older turn must not clear a newer turn's indicator.
        let owner_scope = format!("{}/active-thread", self.scope);
        let owner_key = json!([message.channel, message.thread]).to_string();
        let owner = self.store.load(&owner_scope, &owner_key)?;
        if first || owner.is_none() {
            self.store.compare_exchange(
                &owner_scope,
                &owner_key,
                owner.map(|s| s.revision),
                json!(message.event_id),
            )?;
        } else if owner.is_some_and(|s| s.value != message.event_id) {
            if done {
                record.done = true;
                self.store
                    .compare_exchange(&scope, &key, Some(revision), encode(record)?)?;
            }
            return Ok(());
        }
        if record.next_update > now() {
            return if done {
                Err(Error(
                    "Slack thinking cleanup is waiting for its retry window".into(),
                ))
            } else {
                Ok(())
            };
        }
        let text = if done { "" } else { text };
        if record.text == text && !done {
            return Ok(());
        }
        if done || record.text.is_empty() {
            let endpoint = format!(
                "{}/agents.sessions.setStatus",
                self.endpoint
                    .rsplit_once('/')
                    .map_or(self.endpoint.as_str(), |(base, _)| base)
            );
            let status = if done { "active" } else { "processing" };
            match self.post_to(
                &endpoint,
                &json!({"channel_id":message.channel,"thread_ts":message.thread,"status":status}),
            ) {
                SlackReplyStatus::Sent => {}
                SlackReplyStatus::RetryAt(at) => {
                    record.next_update = at;
                    self.store
                        .compare_exchange(&scope, &key, Some(revision), encode(record)?)?;
                    return Err(Error("Slack session status was rate limited".into()));
                }
                _ => return Err(Error("Slack session status unavailable".into())),
            }
        }
        // This supported compatibility API retains truthful free-text tool labels.
        // Unlike posting a message, setting the same status again is idempotent.
        let endpoint = format!(
            "{}/assistant.threads.setStatus",
            self.endpoint
                .rsplit_once('/')
                .map_or(self.endpoint.as_str(), |(base, _)| base)
        );
        let result = self.post_to(
            &endpoint,
            &json!({
                "channel_id": message.channel, "thread_ts": message.thread, "status": text
            }),
        );
        match result {
            SlackReplyStatus::Sent => {
                record.text = text.into();
                record.done = done;
                record.next_update = 0;
            }
            SlackReplyStatus::RetryAt(at) => {
                record.next_update = at;
                self.store
                    .compare_exchange(&scope, &key, Some(revision), encode(record)?)?;
                return Err(Error("Slack thinking status was rate limited".into()));
            }
            _ => {
                return Err(Error(
                    "Slack native thinking status unavailable; check Agent view and permissions"
                        .into(),
                ));
            }
        }
        self.store
            .compare_exchange(&scope, &key, Some(revision), encode(record)?)?;
        Ok(())
    }
    fn set_status(&self, message: &SlackMessage, text: &str, done: bool) -> Result<()> {
        let scope = self.status_scope();
        let key = Self::status_key(message);
        let saved = self.store.load(&scope, &key)?;
        let native = saved
            .as_ref()
            .map(decode::<StatusRecord>)
            .transpose()?
            .map_or(self.native_progress, |record| record.native);
        if native {
            return self.set_native_status(message, text, done, saved);
        }
        if let Some(saved) = saved {
            let mut record: StatusRecord = decode(&saved)?;
            if record.done {
                return Ok(());
            }
            if record.next_update > now() {
                return if done {
                    Err(Error(
                        "Slack progress cleanup is waiting for its retry window".into(),
                    ))
                } else {
                    Ok(())
                };
            }
            if record.text == text {
                if done {
                    record.done = true;
                    self.store.compare_exchange(
                        &scope,
                        &key,
                        Some(saved.revision),
                        encode(record)?,
                    )?;
                }
                return Ok(());
            }
            let Some(ts) = &record.ts else {
                return Ok(());
            };
            let result=self.post_to(&self.update_endpoint(),&json!({"channel":message.channel,"ts":ts,"text":text,"parse":"none","mrkdwn":false,"link_names":false,"unfurl_links":false,"unfurl_media":false}));
            if let SlackReplyStatus::RetryAt(at) = result {
                record.next_update = at;
                self.store
                    .compare_exchange(&scope, &key, Some(saved.revision), encode(record)?)?;
                return if done {
                    Err(Error("Slack progress cleanup was rate limited".into()))
                } else {
                    Ok(())
                };
            }
            if result != SlackReplyStatus::Sent {
                if done {
                    record.done = true;
                    self.store.compare_exchange(
                        &scope,
                        &key,
                        Some(saved.revision),
                        encode(record)?,
                    )?;
                }
                return Err(Error("Slack progress update unavailable".into()));
            }
            record.text = text.into();
            record.done = done;
            self.store
                .compare_exchange(&scope, &key, Some(saved.revision), encode(record)?)?;
            return Ok(());
        }
        if done {
            return Ok(());
        }
        // Claim before the external effect; never repeat an ambiguous placeholder creation.
        let revision = self.store.compare_exchange(
            &scope,
            &key,
            None,
            encode(StatusRecord {
                ts: None,
                text: text.into(),
                done: false,
                answer_id: None,
                next_update: 0,
                native: false,
            })?,
        )?;
        let payload = json!({"channel":message.channel,"thread_ts":message.thread,"text":text,"parse":"none","mrkdwn":false,"link_names":false,"unfurl_links":false,"unfurl_media":false});
        let response = self
            .client
            .post(&self.endpoint)
            .bearer_auth(&self.bot_token)
            .json(&payload)
            .send();
        let ts = response
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|r| r.json::<Value>().ok())
            .filter(|v| v["ok"] == true)
            .and_then(|v| {
                v["ts"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            });
        let confirmed = ts.is_some();
        self.store.compare_exchange(
            &scope,
            &key,
            Some(revision),
            encode(StatusRecord {
                ts,
                text: text.into(),
                done: false,
                answer_id: None,
                next_update: 0,
                native: false,
            })?,
        )?;
        if confirmed {
            Ok(())
        } else {
            Err(Error(
                "Slack progress creation unconfirmed; not retried".into(),
            ))
        }
    }
    pub(super) fn finish_status(&self, message: &SlackMessage, status: RunStatus) -> Result<()> {
        self.finish_status_reason(message, status, None)
    }
    pub(super) fn finish_status_reason(
        &self,
        message: &SlackMessage,
        status: RunStatus,
        reason: Option<agent360_core::StopReason>,
    ) -> Result<()> {
        let terminal_message = if reason == Some(agent360_core::StopReason::DeadlineExceeded) {
            "Run stopped because its time limit was reached. Completed actions remain recorded."
        } else if status == RunStatus::Cancelled {
            "Run stopped. Completed actions remain recorded."
        } else {
            "The request failed. Please try again."
        };
        let saved = self
            .store
            .load(&self.status_scope(), &Self::status_key(message))?;
        let native = saved
            .as_ref()
            .map(decode::<StatusRecord>)
            .transpose()?
            .map_or(self.native_progress, |record| record.native);
        if native {
            if matches!(status, RunStatus::Failed | RunStatus::Cancelled) {
                self.deliver(
                    &message.channel,
                    &message.thread,
                    &json!(terminal_message),
                    &json!(["progress-failure", message.event_id]).to_string(),
                )?;
            }
            if matches!(
                status,
                RunStatus::Succeeded
                    | RunStatus::Failed
                    | RunStatus::Cancelled
                    | RunStatus::WaitingForApproval
            ) {
                return self.set_status(message, "", true);
            }
            return Ok(());
        }
        match status {
            RunStatus::Succeeded => self.set_status(message, "Completed.", true),
            RunStatus::Failed | RunStatus::Cancelled => {
                let saved = self
                    .store
                    .load(&self.status_scope(), &Self::status_key(message))?;
                let visible = saved
                    .as_ref()
                    .map(decode::<StatusRecord>)
                    .transpose()?
                    .is_some_and(|r| r.ts.is_some());
                if visible {
                    self.set_status(message, terminal_message, true)
                } else {
                    self.deliver(
                        &message.channel,
                        &message.thread,
                        &json!(terminal_message),
                        &json!(["progress-failure", message.event_id]).to_string(),
                    )
                }
            }
            RunStatus::WaitingForApproval => {
                self.set_status(message, "Waiting for approval.", false)
            }
            _ => Ok(()),
        }
    }
    pub(super) fn reply_with_status(
        &self,
        message: &SlackMessage,
        content: &Value,
        id: &str,
    ) -> Result<()> {
        let scope = self.status_scope();
        let key = Self::status_key(message);
        if let Some(saved) = self.store.load(&scope, &key)? {
            let mut record: StatusRecord = decode(&saved)?;
            if record.native {
                return self.deliver(&message.channel, &message.thread, content, id);
            }
            if record
                .answer_id
                .as_deref()
                .is_some_and(|previous| previous != id)
            {
                return self.deliver(&message.channel, &message.thread, content, id);
            }
            if let Some(ts) = &record.ts {
                let mut payload = formatted_reply(content);
                payload["channel"] = json!(message.channel);
                payload["ts"] = json!(ts);
                self.deliver_payload_to(id, &payload, true)?;
                record.done = true;
                record.answer_id = Some(id.into());
                self.store
                    .compare_exchange(&scope, &key, Some(saved.revision), encode(record)?)?;
                return Ok(());
            }
        }
        self.deliver(&message.channel, &message.thread, content, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Mutex,
        thread,
        time::Duration,
    };
    type Requests = Arc<Mutex<Vec<(String, Value)>>>;
    fn fixture(responses: Vec<u16>) -> (SlackWebDelivery, Requests, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(vec![]));
        let captured = seen.clone();
        let worker = thread::spawn(move || {
            for status in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = vec![];
                let mut buffer = [0; 4096];
                let (head, body) = loop {
                    let n = stream.read(&mut buffer).unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&buffer[..n]);
                    if let Some(end) = bytes.windows(4).position(|s| s == b"\r\n\r\n") {
                        let head = String::from_utf8(bytes[..end].to_vec()).unwrap();
                        let len = head
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap();
                        if bytes.len() >= end + 4 + len {
                            break (
                                head,
                                serde_json::from_slice(&bytes[end + 4..end + 4 + len]).unwrap(),
                            );
                        }
                    }
                };
                captured
                    .lock()
                    .unwrap()
                    .push((head.lines().next().unwrap().into(), body));
                let body = if status == 200 {
                    json!({"ok":true,"ts":"100.1"}).to_string()
                } else {
                    json!({"ok":false}).to_string()
                };
                let extra = if status == 429 {
                    "Retry-After: 60\r\n"
                } else {
                    ""
                };
                write!(stream,"HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n{extra}\r\n{body}",body.len()).unwrap();
            }
        });
        let mut delivery = SlackWebDelivery::new(
            Arc::new(agent360_storage::MemoryRunStore::default()),
            "app",
            "slack",
            "team",
            "xoxb-fixture".into(),
        )
        .unwrap();
        delivery.endpoint = format!("http://{address}/api/chat.postMessage");
        delivery.native_progress = false;
        (delivery, seen, worker)
    }
    fn message() -> SlackMessage {
        SlackMessage {
            message_ts: None,
            event_id: "event".into(),
            team: "team".into(),
            external_user: "user".into(),
            channel: "channel".into(),
            thread: "100.0".into(),
            agent: "main".into(),
            content: json!("private prompt"),
        }
    }
    #[test]
    fn old_stop_cleanup_cannot_clear_a_new_turns_native_indicator() {
        let (mut delivery, seen, worker) = fixture(vec![200; 4]);
        delivery.native_progress = true;
        let old = message();
        delivery.observer(&old).emit(event(AgentPhase::Started));
        let mut new = old.clone();
        new.event_id = "new-turn".into();
        delivery.observer(&new).emit(event(AgentPhase::Started));
        delivery.clear_status(&old).unwrap();
        delivery.observer(&old).emit(event(AgentPhase::ToolStarted));
        worker.join().unwrap();
        assert_eq!(seen.lock().unwrap().len(), 4);
        assert_eq!(
            seen.lock().unwrap().last().unwrap().1["status"],
            "Working on your request…"
        );
    }

    #[test]
    fn stop_snapshot_is_durable_and_does_not_expand_on_retry() {
        let (delivery, _, worker) = fixture(vec![]);
        let work = crate::slack::SlackWork {
            run_id: "first".into(),
            surface: "slack".into(),
            trigger: "message".into(),
            message: message(),
        };
        let targets = delivery
            .stop_targets("stop-event", vec![work.clone()])
            .unwrap();
        assert_eq!(targets[0].run_id, "first");
        let mut later = work;
        later.run_id = "later".into();
        assert_eq!(
            delivery.stop_targets("stop-event", vec![later]).unwrap()[0].run_id,
            "first"
        );
        worker.join().unwrap();
    }

    #[test]
    fn markdown_agenda_uses_native_blocks_for_new_and_legacy_replies() {
        let markdown = "### **Internal Demo Agenda: Acme**\n\n**Objective:** Align the team.\n\n1. **Lead Overview (5 mins)**\n   - Company: Acme\n   - Review [pricing](https://example.com/pricing).\n\n```rust\nlet seats = 50;\n```\n\n**Next step:** Prepare the demo.";
        for legacy in [false, true] {
            let (mut delivery, seen, worker) = fixture(vec![200; if legacy { 2 } else { 1 }]);
            delivery.native_progress = !legacy;
            let message = message();
            if legacy {
                delivery.observer(&message).emit(event(AgentPhase::Started));
            }
            delivery
                .reply_with_status(&message, &json!(markdown), "markdown-answer")
                .unwrap();
            // A retry must not duplicate the formatted answer.
            delivery
                .reply_with_status(&message, &json!(markdown), "markdown-answer")
                .unwrap();
            worker.join().unwrap();
            let requests = seen.lock().unwrap();
            let (path, payload) = requests.last().unwrap();
            assert!(path.contains(if legacy {
                "chat.update"
            } else {
                "chat.postMessage"
            }));
            assert_eq!(
                payload["blocks"],
                json!([{"type":"markdown", "text":markdown}])
            );
            assert_eq!(payload["text"], markdown);
            assert_eq!(payload["mrkdwn"], false);
            assert_eq!(payload["unfurl_links"], false);
        }
    }

    #[test]
    fn markdown_character_limit_preserves_unicode_and_oversized_text() {
        let at_limit = "界".repeat(12_000);
        let rendered = formatted_reply(&json!(at_limit));
        assert_eq!(rendered["blocks"][0]["text"], at_limit);
        let too_long = format!("{at_limit}界");
        let rendered = formatted_reply(&json!(too_long));
        assert_eq!(rendered["text"], too_long);
        assert_eq!(rendered["blocks"], json!([]));
        assert_eq!(rendered["mrkdwn"], false);
    }

    #[test]
    fn existing_message_record_keeps_its_timestamp_after_native_upgrade() {
        let (mut delivery, seen, worker) = fixture(vec![200, 200]);
        delivery.native_progress = true;
        let message = message();
        // Pre-upgrade records have no presentation discriminator.
        delivery.store.compare_exchange(&delivery.status_scope(), &SlackWebDelivery::status_key(&message), None,
            json!({"ts":"legacy-ts", "text":"Working on your request…", "done":false, "next_update":0})).unwrap();
        delivery
            .observer(&message)
            .emit(event(AgentPhase::ToolStarted));
        delivery
            .reply_with_status(&message, &json!("answer"), "answer")
            .unwrap();
        worker.join().unwrap();
        for (path, payload) in seen.lock().unwrap().iter() {
            assert!(path.contains("chat.update"));
            assert_eq!(payload["ts"], "legacy-ts");
        }
    }

    #[test]
    fn native_thinking_is_coalesced_and_cleared_with_a_separate_idempotent_answer() {
        let (mut delivery, seen, worker) = fixture(vec![200; 6]);
        delivery.native_progress = true;
        let message = message();
        let sink = delivery.observer(&message);
        sink.emit(event(AgentPhase::Started));
        sink.emit(event(AgentPhase::ModelStarted)); // Same truthful label: no extra call.
        sink.emit(event(AgentPhase::ToolStarted));
        delivery
            .reply_with_status(&message, &json!("final answer"), "answer")
            .unwrap();
        delivery
            .reply_with_status(&message, &json!("final answer"), "answer")
            .unwrap();
        delivery
            .finish_status(&message, RunStatus::Succeeded)
            .unwrap();
        delivery
            .finish_status(&message, RunStatus::Succeeded)
            .unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert!(requests[0].0.contains("agents.sessions.setStatus"));
        assert_eq!(requests[0].1["status"], "processing");
        assert!(requests[1].0.contains("assistant.threads.setStatus"));
        assert_eq!(requests[1].1["channel_id"], "channel");
        assert_eq!(requests[1].1["thread_ts"], "100.0");
        assert!(
            requests[2].1["status"]
                .as_str()
                .unwrap()
                .starts_with("Using ")
        );
        assert!(requests[3].0.contains("chat.postMessage"));
        assert_eq!(requests[3].1["text"], "final answer");
        assert_eq!(requests[4].1["status"], "active");
        assert_eq!(requests[5].1["status"], "");
        assert!(
            requests
                .iter()
                .all(|(_, v)| !v.to_string().contains("private prompt"))
        );
    }

    #[test]
    fn native_failure_clears_loading_and_delivers_only_one_generic_error() {
        let (mut delivery, seen, worker) = fixture(vec![200; 5]);
        delivery.native_progress = true;
        let message = message();
        let sink = delivery.observer(&message);
        sink.emit(event(AgentPhase::Started));
        sink.emit(event(AgentPhase::Failed));
        delivery.finish_status(&message, RunStatus::Failed).unwrap();
        delivery.finish_status(&message, RunStatus::Failed).unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests[3].1["status"], "");
        assert!(requests[4].0.contains("chat.postMessage"));
        assert_eq!(
            requests[4].1["text"],
            "The request failed. Please try again."
        );
    }

    #[test]
    fn native_approval_cleanup_retains_rate_limit_until_retry() {
        let (mut delivery, seen, worker) = fixture(vec![200, 200, 429, 200, 200]);
        delivery.native_progress = true;
        let message = message();
        delivery.observer(&message).emit(event(AgentPhase::Started));
        assert!(
            delivery
                .finish_status(&message, RunStatus::WaitingForApproval)
                .is_err()
        );
        assert!(
            delivery
                .finish_status(&message, RunStatus::WaitingForApproval)
                .is_err()
        );
        let scope = delivery.status_scope();
        let key = SlackWebDelivery::status_key(&message);
        let saved = delivery.store.load(&scope, &key).unwrap().unwrap();
        let mut record: StatusRecord = decode(&saved).unwrap();
        assert!(!record.done);
        record.next_update = 0;
        delivery
            .store
            .compare_exchange(&scope, &key, Some(saved.revision), encode(record).unwrap())
            .unwrap();
        delivery
            .finish_status(&message, RunStatus::WaitingForApproval)
            .unwrap();
        worker.join().unwrap();
        assert_eq!(seen.lock().unwrap()[4].1["status"], "");
    }

    #[test]
    fn unavailable_native_indicator_does_not_prevent_final_delivery() {
        let (mut delivery, seen, worker) = fixture(vec![500, 200, 200, 200]);
        delivery.native_progress = true;
        let message = message();
        delivery.observer(&message).emit(event(AgentPhase::Started));
        delivery
            .reply_with_status(&message, &json!("answer"), "answer")
            .unwrap();
        delivery
            .finish_status(&message, RunStatus::Succeeded)
            .unwrap();
        worker.join().unwrap();
        assert!(seen.lock().unwrap()[1].0.contains("chat.postMessage"));
    }
    fn event(phase: AgentPhase) -> AgentProgress {
        AgentProgress {
            agent: "main".into(),
            phase,
            tool: Some("lookup".into()),
        }
    }
    #[test]
    fn status_updates_one_placeholder_and_replaces_it_with_the_final_answer() {
        let (delivery, seen, worker) = fixture(vec![200; 6]);
        let message = message();
        let sink = delivery.progress_sink(&message).unwrap();
        for phase in [
            AgentPhase::Started,
            AgentPhase::ModelStarted,
            AgentPhase::ToolStarted,
            AgentPhase::ToolSucceeded,
            AgentPhase::PreparingResponse,
            AgentPhase::Completed,
        ] {
            sink.emit(event(phase));
        }
        delivery
            .deliver_reply(&message, &json!("Final answer"), "reply-1")
            .unwrap();
        delivery
            .finish_progress(&message, RunStatus::Succeeded)
            .unwrap();
        delivery
            .deliver_reply(&message, &json!("Final answer"), "reply-1")
            .unwrap();
        sink.emit(event(AgentPhase::Started));
        delivery
            .deliver_reply(&message, &json!("Additional answer"), "reply-2")
            .unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 6);
        assert!(requests[0].0.contains("chat.postMessage"));
        assert_eq!(requests[0].1["thread_ts"], "100.0");
        for (path, payload) in &requests[1..5] {
            assert!(path.contains("chat.update"));
            assert_eq!(payload["ts"], "100.1");
            assert!(!payload.to_string().contains("private prompt"));
        }
        assert_eq!(requests[4].1["text"], "Final answer");
        assert!(requests[5].0.contains("chat.postMessage"));
        assert_eq!(requests[5].1["text"], "Additional answer");
    }
    #[test]
    fn failure_finishes_status_without_posting_another_message() {
        let (delivery, seen, worker) = fixture(vec![200; 2]);
        let m = message();
        let sink = delivery.progress_sink(&m).unwrap();
        sink.emit(event(AgentPhase::Started));
        sink.emit(event(AgentPhase::Failed));
        delivery.finish_progress(&m, RunStatus::Failed).unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].1["text"],
            "The request failed. Please try again."
        );
    }
    #[test]
    fn progress_rate_limit_coalesces_intermediate_updates_and_final_answer_is_delivered() {
        let (delivery, seen, worker) = fixture(vec![200, 429, 200]);
        let m = message();
        let sink = delivery.progress_sink(&m).unwrap();
        sink.emit(event(AgentPhase::Started));
        sink.emit(event(AgentPhase::ToolStarted));
        sink.emit(event(AgentPhase::ToolSucceeded));
        sink.emit(event(AgentPhase::PreparingResponse));
        delivery
            .deliver_reply(&m, &json!("Final answer"), "reply")
            .unwrap();
        worker.join().unwrap();
        assert_eq!(seen.lock().unwrap().len(), 3);
    }
    #[test]
    fn unconfirmed_status_creation_is_not_retried_and_final_delivery_still_works() {
        let (delivery, seen, worker) = fixture(vec![500, 200]);
        let m = message();
        let sink = delivery.progress_sink(&m).unwrap();
        sink.emit(event(AgentPhase::Started));
        sink.emit(event(AgentPhase::ModelStarted));
        sink.emit(event(AgentPhase::PreparingResponse));
        delivery
            .deliver_reply(&m, &json!("Final answer"), "reply")
            .unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1].1["text"], "Final answer");
    }

    #[test]
    fn rate_limited_failure_cleanup_can_finish_without_another_status_post() {
        let (delivery, seen, worker) = fixture(vec![200, 429, 200]);
        let m = message();
        let sink = delivery.progress_sink(&m).unwrap();
        sink.emit(event(AgentPhase::Started));
        assert!(delivery.finish_progress(&m, RunStatus::Failed).is_err());
        assert!(delivery.finish_progress(&m, RunStatus::Failed).is_err());
        let scope = delivery.status_scope();
        let key = SlackWebDelivery::status_key(&m);
        let saved = delivery.store.load(&scope, &key).unwrap().unwrap();
        let mut record: StatusRecord = decode(&saved).unwrap();
        record.next_update = 0;
        delivery
            .store
            .compare_exchange(&scope, &key, Some(saved.revision), encode(record).unwrap())
            .unwrap();
        delivery.finish_progress(&m, RunStatus::Failed).unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 3);
        assert!(requests[2].0.contains("chat.update"));
        assert_eq!(
            requests[2].1["text"],
            "The request failed. Please try again."
        );
    }

    #[test]
    fn failed_execution_still_notifies_when_the_status_placeholder_was_unconfirmed() {
        let (delivery, seen, worker) = fixture(vec![500, 200]);
        let m = message();
        delivery
            .progress_sink(&m)
            .unwrap()
            .emit(event(AgentPhase::Started));
        delivery.finish_progress(&m, RunStatus::Failed).unwrap();
        delivery.finish_progress(&m, RunStatus::Failed).unwrap();
        worker.join().unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].1["text"],
            "The request failed. Please try again."
        );
    }
}
