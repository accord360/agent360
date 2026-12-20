//! Proactive notifications share the verified Slack installation, not incoming reply IDs.
use super::*;
use agent360_core::{
    DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink, Invocation,
    ResolvedNotification,
};
use std::io::Read;

#[derive(Clone, Serialize, Deserialize)]
struct SendRecord {
    request: DeliveryRequest,
    outcome: DeliveryOutcome,
}
impl SlackWebDelivery {
    fn notification_scope(&self) -> String {
        format!("{}/notifications", self.scope)
    }
    fn post_notification(
        &self,
        request: &DeliveryRequest,
        context: &Invocation,
    ) -> Result<DeliveryOutcome> {
        context.check_control()?;
        let target: ResolvedNotification = serde_json::from_value(request.content.clone())
            .map_err(|_| Error("invalid resolved notification".into()))?;
        if target.installation != self.team || target.surface != self.surface {
            return Err(Error("notification installation mismatch".into()));
        }
        let mut payload = formatted_reply(request.content.get("ui").unwrap_or(&json!(target.text)));
        let existing: Option<(String, String, String)> = target
            .thread_ref
            .as_deref()
            .map(|t| {
                serde_json::from_str(t).map_err(|_| Error("invalid Slack thread reference".into()))
            })
            .transpose()?;
        if let Some((team, channel, thread)) = &existing {
            if team != &self.team || !channel.starts_with('D') || thread.is_empty() {
                return Err(Error(
                    "Slack notification requires a matching bot DM thread".into(),
                ));
            }
            payload["channel"] = json!(channel);
            payload["thread_ts"] = json!(thread);
        } else {
            if !target.external_user.starts_with('U') {
                return Err(Error("invalid Slack notification member".into()));
            }
            payload["channel"] = json!(target.external_user);
        }
        let scope = self.notification_scope();
        let old = self.store.load(&scope, &request.idempotency_key)?;
        if let Some(old) = &old {
            let record: SendRecord = decode(old)?;
            if record.request != *request {
                return Err(Error("Slack notification logical identity conflict".into()));
            }
            match &record.outcome {
                DeliveryOutcome::Retryable {
                    retry_at_unix_ms, ..
                } if retry_at_unix_ms.is_none_or(|at| agent360_core::unix_time_ms() >= at) => {}
                _ => return Ok(record.outcome),
            }
        }
        let uncertain = DeliveryOutcome::Uncertain {
            message: "Slack notification send was not durably confirmed; reconcile before retry"
                .into(),
        };
        let revision = self.store.compare_exchange(
            &scope,
            &request.idempotency_key,
            old.map(|s| s.revision),
            encode(SendRecord {
                request: request.clone(),
                outcome: uncertain.clone(),
            })?,
        )?;
        let budget = context
            .deadline_unix_ms
            .map(|at| {
                Duration::from_millis(at.saturating_sub(agent360_core::unix_time_ms()).max(1))
            })
            .unwrap_or(Duration::from_secs(constants::SLACK_CONNECT_SECONDS));
        let response = self
            .client
            .post(&self.endpoint)
            .bearer_auth(&self.bot_token)
            .timeout(budget.min(Duration::from_secs(constants::SLACK_CONNECT_SECONDS)))
            .json(&payload)
            .send();
        let outcome = match response {
            Err(_) => uncertain.clone(),
            Ok(response) if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                let wait = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|s| s.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(1);
                DeliveryOutcome::Retryable {
                    message: "Slack notification rate limited".into(),
                    retry_at_unix_ms: Some(
                        agent360_core::unix_time_ms().saturating_add(wait.saturating_mul(1000)),
                    ),
                }
            }
            Ok(response) => {
                let status = response.status();
                let mut bytes = vec![];
                let body = response
                    .take(65537)
                    .read_to_end(&mut bytes)
                    .ok()
                    .filter(|_| bytes.len() <= 65536)
                    .and_then(|_| serde_json::from_slice::<Value>(&bytes).ok());
                match body {
                    Some(body) if status.is_success() && body["ok"] == true => {
                        match (body["channel"].as_str(), body["ts"].as_str()) {
                            (Some(channel), Some(ts))
                                if channel.starts_with('D')
                                    && !ts.is_empty()
                                    && existing
                                        .as_ref()
                                        .is_none_or(|(_, expected, _)| channel == expected) =>
                            {
                                let thread =
                                    existing.as_ref().map(|(_, _, t)| t.as_str()).unwrap_or(ts);
                                DeliveryOutcome::Delivered {
                                    receipt: DeliveryReceipt {
                                        id: json!([channel, ts]).to_string(),
                                        metadata: json!({"conversation_id":target.conversation_id,"channel":channel,"message_ts":ts,"thread_ref":json!([self.team,channel,thread]).to_string()}),
                                    },
                                }
                            }
                            _ => uncertain.clone(),
                        }
                    }
                    Some(body)
                        if status.is_success()
                            && [
                                "invalid_auth",
                                "not_authed",
                                "token_revoked",
                                "account_inactive",
                                "missing_scope",
                                "channel_not_found",
                                "user_not_found",
                                "not_in_channel",
                                "is_archived",
                                "restricted_action",
                                "cannot_dm_bot",
                                "invalid_arguments",
                            ]
                            .contains(&body["error"].as_str().unwrap_or("")) =>
                    {
                        DeliveryOutcome::Rejected {
                            message: format!(
                                "Slack rejected notification: {}",
                                body["error"].as_str().unwrap_or("rejected")
                            ),
                        }
                    }
                    _ => uncertain.clone(),
                }
            }
        };
        self.store.compare_exchange(
            &scope,
            &request.idempotency_key,
            Some(revision),
            encode(SendRecord {
                request: request.clone(),
                outcome: outcome.clone(),
            })?,
        )?;
        Ok(outcome)
    }
}
impl DeliverySink for SlackWebDelivery {
    fn recorded(&self, request: &DeliveryRequest) -> Result<Option<DeliveryOutcome>> {
        let saved = self
            .store
            .load(&self.notification_scope(), &request.idempotency_key)?;
        saved
            .map(|s| {
                let r: SendRecord = decode(&s)?;
                if r.request != *request {
                    return Err(Error("Slack notification identity conflict".into()));
                }
                Ok(r.outcome)
            })
            .transpose()
    }
    fn validate(&self, request: &DeliveryRequest, context: &Invocation) -> Result<()> {
        context.check_control()?;
        let target: ResolvedNotification = serde_json::from_value(request.content.clone())
            .map_err(|_| Error("invalid resolved notification".into()))?;
        if target.installation != self.team
            || target.surface != self.surface
            || !target.external_user.starts_with('U')
        {
            return Err(Error("notification installation/member mismatch".into()));
        }
        if let Some(thread) = target.thread_ref {
            let (team, channel, thread): (String, String, String) =
                serde_json::from_str(&thread)
                    .map_err(|_| Error("invalid Slack thread reference".into()))?;
            if team != self.team || !channel.starts_with('D') || thread.is_empty() {
                return Err(Error("invalid Slack notification DM thread".into()));
            }
        }
        Ok(())
    }
    fn send(&self, request: &DeliveryRequest, context: &Invocation) -> Result<DeliveryOutcome> {
        self.validate(request, context)?;
        self.post_notification(request, context)
    }
    fn reconcile(&self, request: &DeliveryRequest, outcome: &DeliveryOutcome) -> Result<()> {
        if !matches!(
            outcome,
            DeliveryOutcome::Delivered { .. } | DeliveryOutcome::Retryable { .. }
        ) {
            return Err(Error(
                "notification reconciliation requires receipt or safe retry".into(),
            ));
        }
        let scope = self.notification_scope();
        let saved = self
            .store
            .load(&scope, &request.idempotency_key)?
            .ok_or_else(|| Error("Slack notification record missing".into()))?;
        let mut record: SendRecord = decode(&saved)?;
        if record.request != *request
            || !matches!(record.outcome, DeliveryOutcome::Uncertain { .. })
        {
            return Err(Error(
                "Slack notification is not awaiting reconciliation".into(),
            ));
        }
        record.outcome = outcome.clone();
        self.store.compare_exchange(
            &scope,
            &request.idempotency_key,
            Some(saved.revision),
            encode(record)?,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent360_storage::SqliteStore;
    use std::{collections::VecDeque, sync::Mutex};
    struct Fixture {
        endpoint: String,
        requests: Arc<Mutex<Vec<Value>>>,
        stop: Option<tokio::sync::oneshot::Sender<()>>,
        worker: Option<std::thread::JoinHandle<()>>,
    }
    impl Fixture {
        fn new(replies: Vec<(u16, Value)>) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            listener.set_nonblocking(true).unwrap();
            let requests = Arc::new(Mutex::new(vec![]));
            let capture = requests.clone();
            let replies = Arc::new(Mutex::new(VecDeque::from(replies)));
            let (stop, shutdown) = tokio::sync::oneshot::channel();
            let worker = std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(async move {
                        let router = axum::Router::new().route(
                            "/api/chat.postMessage",
                            axum::routing::post(move |axum::Json(payload): axum::Json<Value>| {
                                let capture = capture.clone();
                                let replies = replies.clone();
                                async move {
                                    capture.lock().unwrap().push(payload);
                                    let (status, body) = replies
                                        .lock()
                                        .unwrap()
                                        .pop_front()
                                        .expect("unexpected duplicate Slack post");
                                    (
                                        axum::http::StatusCode::from_u16(status).unwrap(),
                                        [("Retry-After", "0")],
                                        axum::Json(body),
                                    )
                                }
                            }),
                        );
                        axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), router)
                            .with_graceful_shutdown(async {
                                let _ = shutdown.await;
                            })
                            .await
                            .unwrap();
                    })
            });
            Self {
                endpoint: format!("http://{address}/api/chat.postMessage"),
                requests,
                stop: Some(stop),
                worker: Some(worker),
            }
        }
        fn sink(&self, path: &std::path::Path) -> SlackWebDelivery {
            let mut sink = SlackWebDelivery::new(
                Arc::new(SqliteStore::open(path).unwrap()),
                "notifications",
                "slack",
                "TTEST",
                "xoxb-fixture".into(),
            )
            .unwrap();
            sink.endpoint = self.endpoint.clone();
            sink
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = self.stop.take().unwrap().send(());
            self.worker.take().unwrap().join().unwrap();
        }
    }
    fn request(id: &str, existing: bool) -> DeliveryRequest {
        DeliveryRequest {
            idempotency_key: id.into(),
            recipient: "user-1".into(),
            content: json!(ResolvedNotification {
                conversation_id: "conversation-1".into(),
                user_id: "user-1".into(),
                principal: "recipient".into(),
                surface: "slack".into(),
                agent: "gtm".into(),
                installation: "TTEST".into(),
                external_user: "UTEST".into(),
                thread_ref: existing.then(|| json!(["TTEST", "DTEST", "1.0"]).to_string()),
                text: "Notification fixture".into()
            }),
        }
    }
    fn path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "notification-receipts-{}.sqlite",
            agent360_core::telemetry::TraceContext::fresh().trace_id
        ))
    }
    #[test]
    fn new_and_existing_posts_preserve_receipts_after_reopen() {
        let f = Fixture::new(vec![
            (200, json!({"ok":true,"channel":"DTEST","ts":"2.0"})),
            (200, json!({"ok":true,"channel":"DTEST","ts":"3.0"})),
        ]);
        let path = path();
        let first = f
            .sink(&path)
            .send(&request("new", false), &Invocation::default())
            .unwrap();
        assert!(matches!(first, DeliveryOutcome::Delivered { .. }));
        assert_eq!(
            f.sink(&path)
                .send(&request("new", false), &Invocation::default())
                .unwrap(),
            first
        );
        let existing = f
            .sink(&path)
            .send(&request("existing", true), &Invocation::default())
            .unwrap();
        let DeliveryOutcome::Delivered { receipt } = existing else {
            panic!("expected receipt")
        };
        assert_eq!(
            receipt.metadata["thread_ref"],
            json!(["TTEST", "DTEST", "1.0"]).to_string()
        );
        let requests = f.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0]["channel"], "UTEST");
        assert!(requests[0].get("thread_ts").is_none());
        assert_eq!(requests[1]["thread_ts"], "1.0");
        assert_eq!(requests[0]["blocks"][0]["type"], "markdown");
        drop(requests);
        let mut changed = request("new", false);
        changed.content["text"] = json!("changed");
        assert!(
            f.sink(&path)
                .send(&changed, &Invocation::default())
                .is_err()
        );
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn rate_limit_uncertainty_and_reconciliation_never_blindly_repeat_posts() {
        let f = Fixture::new(vec![
            (429, json!({"ok":false})),
            (200, json!({"ok":true,"channel":"DTEST","ts":"4.0"})),
            (500, json!({"ok":false,"error":"internal_error"})),
            (200, json!({"ok":true,"channel":"DTEST","ts":"5.0"})),
        ]);
        let path = path();
        let sink = f.sink(&path);
        assert!(matches!(
            sink.send(&request("limited", false), &Invocation::default())
                .unwrap(),
            DeliveryOutcome::Retryable { .. }
        ));
        assert!(matches!(
            sink.send(&request("limited", false), &Invocation::default())
                .unwrap(),
            DeliveryOutcome::Delivered { .. }
        ));
        let unknown = sink
            .send(&request("unknown", false), &Invocation::default())
            .unwrap();
        assert!(matches!(unknown, DeliveryOutcome::Uncertain { .. }));
        assert_eq!(
            sink.send(&request("unknown", false), &Invocation::default())
                .unwrap(),
            unknown
        );
        assert_eq!(f.requests.lock().unwrap().len(), 3);
        sink.reconcile(
            &request("unknown", false),
            &DeliveryOutcome::Retryable {
                message: "operator verified no send".into(),
                retry_at_unix_ms: None,
            },
        )
        .unwrap();
        assert!(matches!(
            sink.send(&request("unknown", false), &Invocation::default())
                .unwrap(),
            DeliveryOutcome::Delivered { .. }
        ));
        let mut invalid = request("invalid", true);
        invalid.content["installation"] = json!("OTHER");
        assert!(sink.validate(&invalid, &Invocation::default()).is_err());
        assert_eq!(f.requests.lock().unwrap().len(), 4);
        let _ = std::fs::remove_file(path);
    }
}
