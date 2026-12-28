//! Slack Web API replies and the durable work queue shared by both ingress modes.
use crate::{
    constants,
    slack::{SlackDelivery, SlackMessage, SlackWork},
};
use agent360_core::{Error, Result, StateStore, VersionedState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod checks;
mod notifications;
mod progress;

fn safe_block(block: &Value) -> bool {
    let plain = |v: &Value, max: usize| {
        v["type"] == "plain_text"
            && v["text"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && s.chars().count() <= max)
    };
    match block["type"].as_str() {
        Some("section") => {
            block.as_object().is_some_and(|v| v.len() == 2) && plain(&block["text"], 3000)
        }
        Some("actions") => {
            block.as_object().is_some_and(|v| v.len() == 2)
                && block["elements"].as_array().is_some_and(|v| {
                    v.len() == 1 && {
                        let b = &v[0];
                        b["type"] == "button"
                            && b["action_id"] == "agent360_view"
                            && b.as_object().is_some_and(|o| o.len() == 4)
                            && plain(&b["text"], 75)
                            && b["value"].as_str().is_some_and(|s| {
                                s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit())
                            })
                    }
                })
        }
        _ => false,
    }
}
/// Slack's legacy `mrkdwn` is not standard Markdown. Let Slack translate LLM
/// Markdown into native rich-text blocks; keep the complete text as an accessible
/// notification fallback. Oversized replies retain the existing plain-text path.
fn formatted_reply(content: &Value) -> Value {
    let content =
        if content["a2ui"].is_array() && content["text"].is_string() && content.get("ui").is_some()
        {
            &content["ui"]
        } else {
            content
        };
    if let (Some(text), Some(blocks)) = (
        content.get("text").and_then(Value::as_str),
        content.get("blocks").and_then(Value::as_array),
    ) && !text.contains(['<', '>', '@'])
        && text.len() <= 3000
        && blocks.len() <= 50
        && blocks.iter().all(safe_block)
    {
        return json!({"text":text,"blocks":blocks,"mrkdwn":false,"parse":"none","link_names":false,"unfurl_links":false,"unfurl_media":false});
    }
    if content["degraded"] == true {
        return json!({"text":content["fallback"],"blocks":[],"mrkdwn":false,"parse":"none","link_names":false,"unfurl_links":false,"unfurl_media":false});
    }
    let text = content
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| content.to_string());
    let blocks = if !text.is_empty() && text.chars().count() <= 12_000 {
        json!([{"type":"markdown", "text":text}])
    } else {
        json!([])
    };
    json!({"text":text, "blocks":blocks, "mrkdwn":false, "parse":"none", "link_names":false,
        "unfurl_links":false, "unfurl_media":false})
}

#[derive(Clone)]
pub struct SlackWebDelivery {
    store: Arc<dyn StateStore>,
    scope: String,
    surface: String,
    team: String,
    bot_token: String,
    bot_user: Option<String>,
    client: reqwest::blocking::Client,
    endpoint: String,
    native_progress: bool,
    checks: Arc<checks::Checks>,
}

#[derive(Deserialize, Serialize)]
struct WorkRecord {
    work: Option<SlackWork>,
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlackReplyStatus {
    Sending(u64),
    Sent,
    RetryAt(u64),
    Rejected,
    Uncertain,
}

impl SlackWebDelivery {
    /// Resolve the workspace from the installed Slack bot token.
    /// Construct this synchronous adapter outside async tasks.
    pub fn discover(
        store: Arc<dyn StateStore>,
        application: &str,
        surface: &str,
        bot_token: String,
    ) -> Result<Self> {
        let client = Self::client(&bot_token)?;
        let installation = Self::verified_installation(&client, &bot_token)?;
        let team = Self::workspace_from_auth(&installation)?;
        let bot_user = installation["user_id"]
            .as_str()
            .filter(|user| !user.trim().is_empty())
            .ok_or_else(|| Error("Slack did not verify a bot identity for this token".into()))?;
        let mut delivery =
            Self::for_workspace(store, application, surface, team, bot_token, client)?;
        delivery.bot_user = Some(bot_user.into());
        Ok(delivery)
    }

    /// Read-only installation probe. Never construct a delivery or pin a workspace here.
    pub(crate) fn inspect_bot(token: &str) -> Result<(String, String)> {
        let client = Self::client(token)?;
        let identity = Self::verified_installation(&client, token)?;
        let team = Self::workspace_from_auth(&identity)?;
        let user = identity["user_id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error("Slack bot identity missing".into()))?;
        Ok((team, user.to_owned()))
    }

    /// Construct an adapter pinned to a previously configured workspace.
    /// API startup checks the token against the workspace before serving.
    pub fn new(
        store: Arc<dyn StateStore>,
        application: &str,
        surface: &str,
        team: &str,
        bot_token: String,
    ) -> Result<Self> {
        let client = Self::client(&bot_token)?;
        Self::for_workspace(store, application, surface, team.into(), bot_token, client)
    }

    fn client(bot_token: &str) -> Result<reqwest::blocking::Client> {
        if !bot_token
            .strip_prefix("xoxb-")
            .is_some_and(|rest| !rest.trim().is_empty())
        {
            return Err(Error(
                "Slack Web API requires a bot token beginning with xoxb-".into(),
            ));
        }
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(constants::SLACK_CONNECT_SECONDS))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .map_err(|_| Error("cannot initialize Slack Web API client".into()))
    }

    fn for_workspace(
        store: Arc<dyn StateStore>,
        application: &str,
        surface: &str,
        team: String,
        bot_token: String,
        client: reqwest::blocking::Client,
    ) -> Result<Self> {
        if [application, surface, team.as_str()]
            .iter()
            .any(|key| key.trim().is_empty())
        {
            return Err(Error(
                "Slack Web API requires an application, surface and workspace".into(),
            ));
        }
        let scope = json!([constants::SLACK_STORAGE_SCOPE, application, surface, team]).to_string();
        Ok(Self {
            store,
            scope,
            surface: surface.into(),
            team,
            bot_token,
            bot_user: None,
            client,
            endpoint: constants::SLACK_POST_MESSAGE.into(),
            native_progress: true,
            checks: Arc::default(),
        })
    }
    pub(crate) fn begin_check(&self, owner: &str, agent: &str) -> Result<(String, String)> {
        self.checks.start(owner, agent)
    }

    pub(crate) fn check_status(&self, owner: &str, agent: &str, id: &str) -> &'static str {
        self.checks.status(owner, agent, id)
    }

    pub fn workspace(&self) -> &str {
        &self.team
    }

    /// Compatibility presentation for installations without Slack's Agent experience.
    /// The default uses Slack's native thinking indicator and separate final replies.
    pub fn with_message_progress(mut self) -> Self {
        self.native_progress = false;
        self
    }

    pub(crate) fn bot_user(&self) -> Option<&str> {
        self.bot_user.as_deref()
    }

    /// Pin this state namespace to the authenticated bot, including across process restarts.
    pub fn pin_installation(&self) -> Result<()> {
        let Some(bot_user) = &self.bot_user else {
            return Ok(());
        };
        let scope = format!("{}/installation", self.scope);
        if self.store.load(&scope, "bot-user")?.is_none() {
            let result = self
                .store
                .compare_exchange(&scope, "bot-user", None, json!(bot_user));
            if let Err(error) = result
                && self.store.load(&scope, "bot-user")?.is_none()
            {
                return Err(error);
            }
        }
        if self
            .store
            .load(&scope, "bot-user")?
            .is_some_and(|saved| saved.value == *bot_user)
        {
            Ok(())
        } else {
            Err(Error("Slack connection state belongs to a different bot. Register a new Slack surface for this bot.".into()))
        }
    }

    fn verified_installation(client: &reqwest::blocking::Client, token: &str) -> Result<Value> {
        agent360_core::telemetry::observe(agent360_core::telemetry::SLACK_AUTH, || {
            client
                .post(constants::SLACK_AUTH_TEST)
                .bearer_auth(token)
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(reqwest::blocking::Response::json)
                .map_err(|_| Error("cannot verify Slack bot installation".into()))
        })
    }

    fn workspace_from_auth(response: &Value) -> Result<String> {
        response["team_id"]
            .as_str()
            .filter(|team| response["ok"] == true && !team.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| Error("Slack did not verify a workspace for this bot token".into()))
    }

    fn work_scope(&self) -> String {
        format!("{}/work", self.scope)
    }
    fn reply_scope(&self) -> String {
        format!("{}/replies", self.scope)
    }

    pub fn reply_status(&self, reply_id: &str) -> Result<Option<SlackReplyStatus>> {
        self.store
            .load(&self.reply_scope(), reply_id)?
            .map(|state| decode(&state))
            .transpose()
    }

    /// Operator action after checking the recorded Slack channel and thread.
    /// Mark as sent if Slack has the message, or authorize resend if it does not.
    pub fn reconcile_reply(&self, reply_id: &str, delivered: bool) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::RECONCILIATION, || {
            let scope = self.reply_scope();
            let saved = self
                .store
                .load(&scope, reply_id)?
                .ok_or_else(|| Error("Slack reply not found".into()))?;
            match decode::<SlackReplyStatus>(&saved)? {
                SlackReplyStatus::Uncertain => {}
                SlackReplyStatus::Sending(started)
                    if now() > started.saturating_add(constants::SLACK_CONNECT_SECONDS) => {}
                SlackReplyStatus::Sending(_) => {
                    return Err(Error("Slack reply may still be in flight".into()));
                }
                _ => return Err(Error("Slack reply does not require reconciliation".into())),
            }
            let state = if delivered {
                SlackReplyStatus::Sent
            } else {
                SlackReplyStatus::RetryAt(0)
            };
            self.store
                .compare_exchange(&scope, reply_id, Some(saved.revision), encode(state)?)?;
            Ok(())
        })
    }

    fn update_endpoint(&self) -> String {
        format!(
            "{}/chat.update",
            self.endpoint
                .rsplit_once('/')
                .map_or("https://slack.com/api", |p| p.0)
        )
    }
    fn post_to(&self, endpoint: &str, payload: &Value) -> SlackReplyStatus {
        let response = self
            .client
            .post(endpoint)
            .bearer_auth(&self.bot_token)
            .json(payload)
            .send();
        let Ok(response) = response else {
            return SlackReplyStatus::Uncertain;
        };
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let retry = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(constants::SLACK_DEFAULT_RETRY_SECONDS)
                .max(1);
            return SlackReplyStatus::RetryAt(now().saturating_add(retry));
        }
        if response.status().is_server_error() {
            return SlackReplyStatus::Uncertain;
        }
        if !response.status().is_success() {
            return SlackReplyStatus::Rejected;
        }
        match response.json::<Value>() {
            Ok(value) if value["ok"] == true => SlackReplyStatus::Sent,
            Ok(value) if value["ok"] == false && value["error"] == "ratelimited" => {
                SlackReplyStatus::RetryAt(
                    now().saturating_add(constants::SLACK_DEFAULT_RETRY_SECONDS),
                )
            }
            Ok(value)
                if value["ok"] == false
                    && !matches!(
                        value["error"].as_str(),
                        Some(
                            "internal_error"
                                | "fatal_error"
                                | "request_timeout"
                                | "service_unavailable"
                        )
                    ) =>
            {
                SlackReplyStatus::Rejected
            }
            _ => SlackReplyStatus::Uncertain,
        }
    }
}

impl SlackDelivery for SlackWebDelivery {
    fn clear_progress(&self, message: &SlackMessage) -> Result<()> {
        self.clear_status(message)
    }
    fn stop_targets(
        &self,
        event: &str,
        matching: Vec<crate::slack::SlackWork>,
    ) -> Result<Vec<crate::slack::SlackWork>> {
        let scope = format!("{}/stop", self.scope);
        if self.store.load(&scope, event)?.is_none() {
            let result = self
                .store
                .compare_exchange(&scope, event, None, encode(&matching)?);
            if let Err(error) = result
                && self.store.load(&scope, event)?.is_none()
            {
                return Err(error);
            }
        }
        decode(
            &self
                .store
                .load(&scope, event)?
                .ok_or_else(|| Error("Slack Stop state disappeared".into()))?,
        )
    }
    fn progress_sink(
        &self,
        message: &SlackMessage,
    ) -> Option<Arc<dyn agent360_core::ProgressSink>> {
        Some(self.observer(message))
    }
    fn finish_progress(
        &self,
        message: &SlackMessage,
        status: agent360_core::RunStatus,
    ) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::SLACK_STATUS, || {
            if status == agent360_core::RunStatus::Failed {
                self.checks.observe(message, "failed");
            }
            self.finish_status(message, status)
        })
    }
    fn finish_progress_with_reason(
        &self,
        message: &SlackMessage,
        status: agent360_core::RunStatus,
        reason: Option<agent360_core::StopReason>,
    ) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::SLACK_STATUS, || {
            use agent360_core::RunStatus;
            match status {
                RunStatus::WaitingForApproval => self.checks.observe(message, "approval"),
                RunStatus::Failed | RunStatus::Cancelled => self.checks.observe(message, "failed"),
                RunStatus::Succeeded => self.checks.observe(message, "no_reply"),
                _ => {}
            }
            self.finish_status_reason(message, status, reason)
        })
    }
    fn deliver_reply(&self, message: &SlackMessage, content: &Value, id: &str) -> Result<()> {
        let result = self.reply_with_status(message, content, id);
        self.checks.observe(
            message,
            if result.is_ok() {
                "delivered"
            } else {
                "unconfirmed"
            },
        );
        result
    }

    fn validate_connection(&self) -> Result<()> {
        let installation = Self::verified_installation(&self.client, &self.bot_token)?;
        if Self::workspace_from_auth(&installation)? != self.team
            || self
                .bot_user
                .as_deref()
                .is_some_and(|user| installation["user_id"] != user)
        {
            return Err(Error(
                "Slack bot token does not match the configured workspace".into(),
            ));
        }
        Ok(())
    }
    fn accepts(&self, surface: &str, team: &str) -> bool {
        surface == self.surface && team == self.team
    }
    fn observe_admission(&self, message: &SlackMessage, stage: crate::slack::SlackAdmission) {
        use crate::slack::SlackAdmission;
        let status = match stage {
            SlackAdmission::VerifyingMember => "verifying_member",
            SlackAdmission::Unlinked => "unlinked",
            SlackAdmission::IdentityUnavailable => "identity_unavailable",
            SlackAdmission::Rejected => "rejected",
            SlackAdmission::QueueUnavailable => "queue_unavailable",
            SlackAdmission::Accepted => "received",
        };
        self.checks.observe(message, status);
    }
    fn record_work(&self, work: SlackWork) -> Result<bool> {
        let scope = self.work_scope();
        let id = work.run_id.clone();
        if self.store.load(&scope, &id)?.is_none() {
            let result = self.store.compare_exchange(
                &scope,
                &id,
                None,
                encode(WorkRecord { work: Some(work) })?,
            );
            if let Err(error) = result
                && self.store.load(&scope, &id)?.is_none()
            {
                return Err(error);
            }
        }
        Ok(true)
    }
    fn pending_work(&self) -> Result<Vec<SlackWork>> {
        self.store
            .list(&self.work_scope())?
            .into_iter()
            .map(|(_, state)| decode::<WorkRecord>(&state).map(|record| record.work))
            .filter(|record| !matches!(record, Ok(None)))
            .collect::<Result<Vec<_>>>()
            .map(|records| records.into_iter().flatten().collect())
    }
    fn finish_work(&self, run_id: &str) -> Result<()> {
        let scope = self.work_scope();
        if let Some(saved) = self.store.load(&scope, run_id)? {
            self.store.compare_exchange(
                &scope,
                run_id,
                Some(saved.revision),
                encode(WorkRecord { work: None })?,
            )?;
        }
        Ok(())
    }
    fn claim_event(&self, message: &SlackMessage) -> Result<()> {
        let scope = format!("{}/events", self.scope);
        use sha2::{Digest, Sha256};
        let id = &message.event_id;
        let bytes =
            serde_json::to_vec(message).map_err(|_| Error("cannot encode Slack event".into()))?;
        let fingerprint: Vec<u8> = Sha256::digest(bytes).to_vec();
        if self.store.load(&scope, id)?.is_none() {
            let result = self
                .store
                .compare_exchange(&scope, id, None, encode(&fingerprint)?);
            if let Err(error) = result
                && self.store.load(&scope, id)?.is_none()
            {
                return Err(error);
            }
        }
        let saved = self
            .store
            .load(&scope, id)?
            .ok_or_else(|| Error("Slack event state disappeared".into()))?;
        if decode::<Vec<u8>>(&saved)? != fingerprint {
            return Err(Error(
                "duplicate Slack event changed route or payload".into(),
            ));
        }
        Ok(())
    }
    fn owns_run(&self, run_id: &str) -> Result<bool> {
        Ok(self.store.load(&self.work_scope(), run_id)?.is_some())
    }
    fn request_approval(&self, message: &SlackMessage, run_id: &str, step: &str) -> Result<()> {
        let target = json!({"run_id":run_id, "step":step}).to_string();
        let body = json!({
            "channel":message.channel, "thread_ts":message.thread, "text":"Agent360 approval requested",
            "blocks":[{"type":"actions","elements":[
                {"type":"button","text":{"type":"plain_text","text":"Approve"},"action_id":constants::APPROVE_ACTION,"value":target},
                {"type":"button","text":{"type":"plain_text","text":"Deny"},"action_id":constants::DENY_ACTION,"value":target}
            ]}]
        });
        self.deliver_payload(&json!(["approval", run_id, step]).to_string(), &body)
    }
    fn deliver(&self, channel: &str, thread: &str, content: &Value, id: &str) -> Result<()> {
        let mut payload = formatted_reply(content);
        payload["channel"] = json!(channel);
        payload["thread_ts"] = json!(thread);
        self.deliver_payload(id, &payload)
    }
}
impl SlackWebDelivery {
    fn deliver_payload(&self, id: &str, payload: &Value) -> Result<()> {
        self.deliver_payload_to(id, payload, false)
    }
    fn deliver_payload_to(&self, id: &str, payload: &Value, update: bool) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::DELIVERY, || {
            let scope = self.reply_scope();
            let saved = self.store.load(&scope, id)?;
            if let Some(saved) = &saved {
                match decode::<SlackReplyStatus>(saved)? {
                    SlackReplyStatus::Sent => return Ok(()),
                    SlackReplyStatus::RetryAt(at) if at <= now() => {}
                    SlackReplyStatus::RetryAt(_) => {
                        return Err(Error("Slack reply is waiting for its retry window".into()));
                    }
                    SlackReplyStatus::Rejected => {
                        return Err(Error("Slack rejected the reply".into()));
                    }
                    _ => return Err(Error("Slack reply requires operator reconciliation".into())),
                }
            }
            let revision = self.store.compare_exchange(
                &scope,
                id,
                saved.map(|s| s.revision),
                encode(SlackReplyStatus::Sending(now()))?,
            )?;
            let endpoint = if update {
                self.update_endpoint()
            } else {
                self.endpoint.clone()
            };
            let result = self.post_to(&endpoint, payload);
            match &result {
                SlackReplyStatus::Sent => tracing::info!("Slack reply delivery confirmed"),
                SlackReplyStatus::RetryAt(_) => {
                    agent360_core::telemetry::metrics::retry(agent360_core::telemetry::DELIVERY);
                    tracing::warn!("Slack reply rate limited; durable retry scheduled");
                }
                SlackReplyStatus::Rejected => tracing::warn!("Slack reply rejected"),
                _ => tracing::warn!(
                    "Slack reply delivery uncertain; operator reconciliation required"
                ),
            }
            let sent = result == SlackReplyStatus::Sent;
            self.store
                .compare_exchange(&scope, id, Some(revision), encode(result)?)?;
            if sent {
                Ok(())
            } else {
                Err(Error("Slack reply was not confirmed".into()))
            }
        })
    }
}

fn encode(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|_| Error("cannot encode Slack delivery state".into()))
}
fn decode<T: serde::de::DeserializeOwned>(state: &VersionedState) -> Result<T> {
    serde_json::from_value(state.value.clone())
        .map_err(|_| Error("invalid Slack delivery state".into()))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent360_storage::SqliteStore;
    use axum::{
        Json, Router, extract::State, http::HeaderMap, response::IntoResponse, routing::post,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn workspace_discovery_requires_successful_auth_and_a_workspace() {
        let parse = SlackWebDelivery::workspace_from_auth;
        assert_eq!(
            parse(&json!({"ok":true,"team_id":"T_FIXTURE"})).unwrap(),
            "T_FIXTURE"
        );
        assert!(parse(&json!({"ok":false,"team_id":"T_FIXTURE"})).is_err());
        assert!(parse(&json!({"ok":true,"team_id":""})).is_err());
        assert!(parse(&json!({"ok":true})).is_err());
    }

    #[test]
    fn authenticated_bot_is_pinned_per_application_and_surface() {
        let store = Arc::new(agent360_storage::MemoryRunStore::default());
        let make = |application, surface, bot: &str| {
            let mut delivery = SlackWebDelivery::new(
                store.clone(),
                application,
                surface,
                "team",
                "xoxb-fixture".into(),
            )
            .unwrap();
            delivery.bot_user = Some(bot.into());
            delivery
        };
        make("app", "sales", "first-bot")
            .pin_installation()
            .unwrap();
        assert!(
            make("app", "sales", "other-bot")
                .pin_installation()
                .is_err()
        );
        make("app", "hr", "other-bot").pin_installation().unwrap();
        make("other-app", "sales", "other-bot")
            .pin_installation()
            .unwrap();
    }

    #[test]
    fn durable_replies_honor_rate_limits_and_reconcile_ambiguous_sends() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!(
            "http://{}/api/chat.postMessage",
            listener.local_addr().unwrap()
        );
        let (shutdown, done) = tokio::sync::oneshot::channel::<()>();
        let requests = Arc::new(AtomicUsize::new(0));
        let fixture = requests.clone();
        let server = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let router = Router::new()
                        .route(
                            "/api/chat.postMessage",
                            post(
                                |State(calls): State<Arc<AtomicUsize>>,
                                 headers: HeaderMap,
                                 Json(payload): Json<Value>| async move {
                                    assert_eq!(headers["authorization"], "Bearer xoxb-fixture");
                                    assert_eq!(payload["channel"], "channel");
                                    assert_eq!(payload["thread_ts"], "1.2");
                                    assert_eq!(payload["text"], "resolved reply");
                                    match calls.fetch_add(1, Ordering::SeqCst) {
                                        0 => (
                                            axum::http::StatusCode::TOO_MANY_REQUESTS,
                                            [("retry-after", "60")],
                                            "",
                                        )
                                            .into_response(),
                                        1 => axum::http::StatusCode::BAD_GATEWAY.into_response(),
                                        _ => Json(json!({"ok":true,"ts":"1.3"})).into_response(),
                                    }
                                },
                            ),
                        )
                        .with_state(fixture);
                    axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), router)
                        .with_graceful_shutdown(async {
                            let _ = done.await;
                        })
                        .await
                        .unwrap();
                });
        });
        let path = std::env::temp_dir().join(format!(
            "agent360-slack-{}.sqlite",
            agent360_core::telemetry::TraceContext::fresh().trace_id
        ));
        let open = || {
            let mut sink = SlackWebDelivery::new(
                Arc::new(SqliteStore::open(&path).unwrap()),
                "app",
                "slack",
                "team",
                "xoxb-fixture".into(),
            )
            .unwrap();
            sink.endpoint.clone_from(&endpoint);
            sink
        };
        let send = |sink: &SlackWebDelivery, id| {
            sink.deliver("channel", "1.2", &json!("resolved reply"), id)
        };
        {
            let sink = open();
            assert!(send(&sink, "rate-limited").is_err());
            assert!(send(&sink, "rate-limited").is_err());
            let record = sink
                .store
                .load(&sink.reply_scope(), "rate-limited")
                .unwrap()
                .unwrap();
            assert!(
                matches!(decode::<SlackReplyStatus>(&record).unwrap(), SlackReplyStatus::RetryAt(at) if at > now())
            );
            assert!(send(&sink, "ambiguous").is_err());
            assert_eq!(requests.load(Ordering::SeqCst), 2);
        }
        let sink = open();
        let mut event = SlackMessage {
            message_ts: None,
            event_id: "event".into(),
            team: "team".into(),
            external_user: "user".into(),
            channel: "channel".into(),
            thread: "1.2".into(),
            agent: "sales".into(),
            content: json!("fixture"),
        };
        assert!(sink.accepts("slack", "team"));
        assert!(!sink.accepts("slack", "other-team"));
        sink.claim_event(&event).unwrap();
        sink.claim_event(&event).unwrap();
        let work = SlackWork {
            run_id: "run-fixture".into(),
            surface: "slack".into(),
            trigger: "user-message".into(),
            message: event.clone(),
        };
        sink.record_work(work.clone()).unwrap();
        drop(sink);
        let sink = open();
        assert_eq!(sink.pending_work().unwrap().len(), 1);
        event.agent = "different-agent".into();
        assert!(sink.claim_event(&event).is_err());
        sink.finish_work("run-fixture").unwrap();
        sink.record_work(work).unwrap();
        assert!(sink.pending_work().unwrap().is_empty());
        assert!(send(&sink, "ambiguous").is_err());
        assert_eq!(requests.load(Ordering::SeqCst), 2);
        sink.reconcile_reply("ambiguous", false).unwrap();
        send(&sink, "ambiguous").unwrap();
        send(&sink, "ambiguous").unwrap();
        assert_eq!(requests.load(Ordering::SeqCst), 3);
        shutdown.send(()).unwrap();
        server.join().unwrap();
        drop(sink);
        std::fs::remove_file(path).unwrap();
    }
}
