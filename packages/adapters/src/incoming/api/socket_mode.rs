//! Native Slack Socket Mode. The WebSocket lifetime belongs to API startup.
use crate::constants;
use agent360_core::{Error, Result, telemetry};
use futures_util::{SinkExt, StreamExt, stream::FuturesUnordered};
use serde_json::{Value, json};
use std::{future::Future, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::watch,
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    WebSocketStream, connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

pub struct SocketModeConfig {
    pub app_token: String,
    pub surface: String,
    pub agent: String,
}

impl SocketModeConfig {
    pub(crate) fn validate(&self) -> Result<()> {
        if !self
            .app_token
            .strip_prefix("xapp-")
            .is_some_and(|s| !s.is_empty())
            || self.surface.trim().is_empty()
            || self.agent.trim().is_empty()
        {
            return Err(Error(
                "Socket Mode requires an app token, surface and agent".into(),
            ));
        }
        Ok(())
    }

    #[tracing::instrument(skip_all, fields(slack_mode = "socket", agent = %self.agent, surface = %self.surface))]
    pub(crate) async fn run<F, Fut>(&self, stop: watch::Receiver<bool>, accept: F) -> Result<()>
    where
        F: Fn(String, Value) -> Fut,
        Fut: Future<Output = Result<()>>,
    {
        tracing::info!("Slack Socket Mode selected; starting client");
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(constants::SLACK_CONNECT_SECONDS))
            .build()
            .map_err(|_| Error("cannot initialize Slack Socket Mode client".into()))?;
        reconnect(stop, || self.connect(&http), accept).await
    }

    async fn connect(
        &self,
        http: &reqwest::Client,
    ) -> Result<Option<WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>>>
    {
        let response = http
            .post(constants::SLACK_SOCKET_OPEN)
            .bearer_auth(&self.app_token)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                // reqwest errors can contain credential-bearing URLs. Log classifications only.
                tracing::warn!(
                    timeout = error.is_timeout(),
                    connect = error.is_connect(),
                    status = error.status().map(|status| status.as_u16()),
                    "Slack Socket Mode apps.connections.open request failed"
                );
                return Ok(None);
            }
        };
        let Ok(response) = response.json::<Value>().await else {
            tracing::warn!("Slack Socket Mode apps.connections.open returned invalid JSON");
            return Ok(None);
        };
        let (fatal, reason) = open_failure(response["error"].as_str().unwrap_or_default());
        if fatal {
            tracing::error!(
                reason,
                "Slack rejected Socket Mode credentials or app configuration"
            );
            return Err(Error(
                "Slack rejected Socket Mode credentials or app configuration".into(),
            ));
        }
        if response["ok"] != true {
            tracing::warn!(
                reason,
                "Slack Socket Mode apps.connections.open was rejected"
            );
            return Ok(None);
        }
        let url = response["url"]
            .as_str()
            .and_then(|url| reqwest::Url::parse(url).ok())
            .filter(|url| {
                url.scheme() == "wss"
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url
                        .host_str()
                        .is_some_and(|host| host.ends_with(".slack.com"))
            })
            .ok_or_else(|| {
                tracing::error!("Slack did not return a valid secure socket URL");
                Error("Slack did not return a valid secure socket URL".into())
            })?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(constants::MAX_HTTP_BODY))
            .max_frame_size(Some(constants::MAX_HTTP_BODY));
        let connection = timeout(
            Duration::from_secs(constants::SLACK_CONNECT_SECONDS),
            connect_async_with_config(url.as_str(), Some(config), true),
        )
        .await;
        Ok(match connection {
            Ok(Ok((socket, _))) => {
                tracing::info!("Slack Socket Mode WebSocket connected; awaiting hello");
                Some(socket)
            }
            Ok(Err(_)) => {
                tracing::warn!("Slack Socket Mode WebSocket handshake or transport failed");
                None
            }
            Err(_) => {
                tracing::warn!("Slack Socket Mode WebSocket connection timed out");
                None
            }
        })
    }
}

// Never echo arbitrary Slack error text: it can contain secrets or user content.
fn open_failure(error: &str) -> (bool, &'static str) {
    match error {
        "invalid_auth" => (true, "invalid_auth"),
        "not_authed" => (true, "not_authed"),
        "token_revoked" => (true, "token_revoked"),
        "missing_scope" => (true, "missing_scope"),
        "not_allowed_token_type" => (true, "not_allowed_token_type"),
        "app_not_in_socket_mode" => (true, "app_not_in_socket_mode"),
        "ratelimited" => (false, "ratelimited"),
        "internal_error" => (false, "internal_error"),
        _ => (false, "unrecognized_api_error"),
    }
}

async fn reconnect<S, C, Connection, F, Accepted>(
    mut stop: watch::Receiver<bool>,
    connect: C,
    accept: F,
) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    C: Fn() -> Connection,
    Connection: Future<Output = Result<Option<WebSocketStream<S>>>>,
    F: Fn(String, Value) -> Accepted,
    Accepted: Future<Output = Result<()>>,
{
    let mut delay = 1;
    loop {
        tracing::info!("Slack Socket Mode connection attempt");
        let started = Instant::now();
        let mut attempt = telemetry::Operation::start(telemetry::SLACK_SOCKET);
        let connection = tokio::select! {
            _ = stop.changed() => {
                attempt.outcome(telemetry::CANCELLED);
                tracing::info!("Slack Socket Mode client stopping");
                return Ok(());
            },
            result = attempt.in_context(connect()) => result,
        };
        if let Some(mut socket) = connection? {
            attempt.success();
            drop(attempt);
            let _connection = telemetry::metrics::Connection::opened(telemetry::SLACK_SOCKET);
            if session(&mut socket, &mut stop, &accept).await == SessionEnd::Shutdown {
                return Ok(());
            }
        } else {
            drop(attempt);
        }
        if started.elapsed().as_secs() >= constants::SLACK_STABLE_CONNECTION_SECONDS {
            delay = 1;
        }
        let context = agent360_core::telemetry::TraceContext::fresh();
        let jitter = u64::from_str_radix(&context.span_id[..4], 16).unwrap_or_default() % 500;
        tracing::warn!(
            retry_in_ms = delay * 1000 + jitter,
            "Slack Socket Mode retry scheduled"
        );
        telemetry::metrics::retry(telemetry::SLACK_SOCKET);
        tokio::select! {
            _ = stop.changed() => {
                tracing::info!("Slack Socket Mode client stopping");
                return Ok(());
            },
            _ = tokio::time::sleep(Duration::from_millis(delay * 1000 + jitter)) => {}
        }
        delay = (delay * 2).min(constants::SLACK_MAX_RECONNECT_SECONDS);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SessionEnd {
    Reconnect,
    Shutdown,
}

async fn session<S, F, Fut>(
    socket: &mut WebSocketStream<S>,
    stop: &mut watch::Receiver<bool>,
    accept: &F,
) -> SessionEnd
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: Fn(String, Value) -> Fut,
    Fut: Future<Output = Result<()>>,
{
    let mut accepted_work = FuturesUnordered::new();
    let mut ready = false;
    let mut idle = Instant::now() + Duration::from_secs(constants::SLACK_SOCKET_IDLE_SECONDS);
    loop {
        let frame = tokio::select! {
            _ = stop.changed() => {
                tracing::info!("Slack Socket Mode client stopping; closing WebSocket");
                let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
                return SessionEnd::Shutdown;
            }
            accepted = accepted_work.next(), if !accepted_work.is_empty() => {
                if let Some((id, true)) = accepted
                    && !ack(socket, id).await
                {
                    tracing::warn!("Slack Socket Mode acknowledgement failed; reconnecting");
                    return SessionEnd::Reconnect;
                }
                continue;
            }
            _ = tokio::time::sleep_until(idle) => {
                tracing::warn!("Slack Socket Mode connection idle timeout; reconnecting");
                return SessionEnd::Reconnect;
            },
            frame = socket.next() => frame,
        };
        idle = Instant::now() + Duration::from_secs(constants::SLACK_SOCKET_IDLE_SECONDS);
        match frame {
            Some(Ok(Message::Text(text))) => {
                let Ok(mut data) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                let kind = data["type"].as_str().unwrap_or_default().to_owned();
                if kind == "hello" && !ready {
                    ready = true;
                    tracing::info!("Slack Socket Mode hello received; connection ready");
                }
                if kind == "disconnect" {
                    let reason = match data["reason"].as_str() {
                        Some("refresh_requested") => "refresh_requested",
                        Some("warning") => "warning",
                        Some("link_disabled") => "link_disabled",
                        _ => "unspecified",
                    };
                    tracing::info!(
                        reason,
                        "Slack requested Socket Mode disconnect; reconnecting"
                    );
                    return SessionEnd::Reconnect;
                }
                let Some(id) = data["envelope_id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                else {
                    continue;
                };
                if matches!(kind.as_str(), "events_api" | "interactive") {
                    if accepted_work.len() < constants::SLACK_MAX_INFLIGHT {
                        let budget = Duration::from_millis(constants::SLACK_ACCEPT_MILLIS);
                        let payload = data["payload"].take();
                        let acceptance = accept(kind, payload);
                        accepted_work.push(async move {
                            let accepted = matches!(timeout(budget, acceptance).await, Ok(Ok(())));
                            (id, accepted)
                        });
                    }
                } else if !ack(socket, id).await {
                    tracing::warn!("Slack Socket Mode acknowledgement failed; reconnecting");
                    return SessionEnd::Reconnect;
                }
            }
            Some(Ok(Message::Ping(_))) => {
                if !matches!(
                    timeout(Duration::from_secs(1), socket.flush()).await,
                    Ok(Ok(()))
                ) {
                    tracing::warn!("Slack Socket Mode heartbeat response failed; reconnecting");
                    return SessionEnd::Reconnect;
                }
            }
            Some(Ok(Message::Pong(_) | Message::Binary(_) | Message::Frame(_))) => {}
            Some(Ok(Message::Close(_))) | None => {
                tracing::info!("Slack Socket Mode WebSocket closed; reconnecting");
                return SessionEnd::Reconnect;
            }
            Some(Err(_)) => {
                tracing::warn!("Slack Socket Mode WebSocket read failed; reconnecting");
                return SessionEnd::Reconnect;
            }
        }
    }
}

async fn ack<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<S>,
    id: String,
) -> bool {
    let body = Message::Text(json!({"envelope_id":id}).to_string().into());
    matches!(
        timeout(
            Duration::from_millis(constants::SLACK_SOCKET_ACK_MILLIS),
            socket.send(body)
        )
        .await,
        Ok(Ok(()))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio_tungstenite::tungstenite::protocol::Role;

    #[test]
    fn api_failure_reasons_are_allowlisted_and_preserve_fatal_behavior() {
        for reason in [
            "invalid_auth",
            "not_authed",
            "token_revoked",
            "missing_scope",
            "not_allowed_token_type",
            "app_not_in_socket_mode",
        ] {
            assert_eq!(open_failure(reason), (true, reason));
        }
        for reason in [
            "xapp-secret",
            "wss://socket.slack.com/?ticket=secret",
            "private message",
        ] {
            assert_eq!(open_failure(reason), (false, "unrecognized_api_error"));
        }
        assert_eq!(open_failure("ratelimited"), (false, "ratelimited"));
    }

    #[tokio::test]
    async fn lifecycle_logs_confirm_hello_without_exposing_frames_or_close_reasons() {
        use tracing::instrument::WithSubscriber;
        let output = crate::observability::tests::LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(output.clone())
            .finish();
        let (_stop, mut rx) = watch::channel(false);
        let (client, peer) = tokio::io::duplex(4096);
        let server = async move {
            let mut slack = WebSocketStream::from_raw_socket(peer, Role::Server, None).await;
            for value in [
                json!({"type":"hello","secret":"xapp-secret"}),
                json!({"type":"disconnect","reason":"wss://socket.slack.com/?ticket=private"}),
            ] {
                slack
                    .send(Message::Text(value.to_string().into()))
                    .await
                    .unwrap();
            }
        };
        let run = async move {
            let mut socket = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
            session(&mut socket, &mut rx, &|_, _| async { Ok(()) }).await
        }
        .with_subscriber(subscriber);
        let (_, end) = tokio::join!(server, run);
        assert_eq!(end, SessionEnd::Reconnect);
        let output = output.text();
        assert!(output.contains("hello received; connection ready"));
        assert!(output.contains("disconnect; reconnecting"));
        for secret in ["xapp-secret", "wss://", "ticket=", "private"] {
            assert!(
                !output.contains(secret),
                "sensitive frame data entered logs"
            );
        }
    }

    #[tokio::test]
    async fn reconnect_acknowledges_each_envelope_only_after_its_acceptance() {
        let (stop, rx) = watch::channel(false);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let probe = seen.clone();
        let fixture = {
            let attempts = attempts.clone();
            move || {
                let number = attempts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let (client, peer) = tokio::io::duplex(4096);
                let stop = stop.clone();
                let seen = seen.clone();
                async move {
                    tokio::spawn(async move {
                        let mut slack =
                            WebSocketStream::from_raw_socket(peer, Role::Server, None).await;
                        let id = format!("envelope-{number}");
                        slack.send(Message::Text(json!({
                            "type":"events_api", "envelope_id":id, "payload":{"event_id":"same-logical-id"}
                        }).to_string().into())).await.unwrap();
                        let ack = timeout(Duration::from_millis(500), slack.next())
                            .await
                            .unwrap()
                            .unwrap()
                            .unwrap()
                            .into_text()
                            .unwrap();
                        assert_eq!(
                            serde_json::from_str::<Value>(&ack).unwrap()["envelope_id"],
                            id
                        );
                        assert_eq!(seen.lock().unwrap().len(), number + 1);
                        if number == 0 {
                            slack
                                .send(Message::Text(
                                    r#"{"type":"disconnect","reason":"refresh_requested"}"#.into(),
                                ))
                                .await
                                .unwrap();
                        } else {
                            stop.send(true).unwrap();
                            assert!(matches!(slack.next().await, Some(Ok(Message::Close(_)))));
                        }
                    });
                    Ok(Some(
                        WebSocketStream::from_raw_socket(client, Role::Client, None).await,
                    ))
                }
            }
        };
        timeout(
            Duration::from_secs(5),
            reconnect(rx, fixture, |kind, payload| {
                let seen = probe.clone();
                async move {
                    assert_eq!(kind, "events_api");
                    seen.lock().unwrap().push(payload["event_id"].clone());
                    Ok(())
                }
            }),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(
            *probe.lock().unwrap(),
            [json!("same-logical-id"), json!("same-logical-id")]
        );
        assert_eq!(attempts.load(std::sync::atomic::Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn pending_or_rejected_acceptance_does_not_acknowledge() {
        let (stop, mut rx) = watch::channel(false);
        let (client, peer) = tokio::io::duplex(4096);
        let test = async move {
            let mut slack = WebSocketStream::from_raw_socket(peer, Role::Server, None).await;
            for id in ["reject", "timeout"] {
                slack
                    .send(Message::Text(
                        json!({
                            "type":"interactive", "envelope_id":id, "payload":{"fixture":id}
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
            }
            let window = Duration::from_millis(constants::SLACK_ACCEPT_MILLIS + 80);
            assert!(timeout(window, slack.next()).await.is_err());
            stop.send(true).unwrap();
            assert!(matches!(slack.next().await, Some(Ok(Message::Close(_)))));
        };
        let run = async move {
            let mut socket = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
            session(&mut socket, &mut rx, &|_, payload: Value| async move {
                if payload["fixture"] == "reject" {
                    return Err(Error("fixture rejection".into()));
                }
                std::future::pending::<Result<()>>().await
            })
            .await
        };
        let (_, state) = tokio::join!(test, run);
        assert_eq!(state, SessionEnd::Shutdown);
    }
}
