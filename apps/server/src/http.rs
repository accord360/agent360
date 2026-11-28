//! HTTP is an adapter: identity is verified by caller-installed host code.
use crate::{
    constants,
    slack_connection::{ResolvedSlackConnections, SlackConnections},
    slack_manifest::SlackManifestConfig,
};
use agent360_core::{Error, Result, RunStore, telemetry};
use agent360_sdk::{
    Agent360Harness, ChatSurface, DispatchResult, IncomingEvent, Trigger, VerifiedCaller,
};
pub use axum::http::HeaderMap;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, Sse},
    },
    routing::post,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{convert::Infallible, sync::Arc};

pub trait IdentityVerifier: Send + Sync {
    fn verify(&self, headers: &HeaderMap) -> Result<VerifiedCaller>;
    /// Return a context only after the host establishes a trusted propagation boundary.
    fn trace_context(&self, _: &HeaderMap) -> Option<telemetry::TraceContext> {
        None
    }
}
pub trait SlackVerifier: Send + Sync {
    /// Verify signature/timestamp/installation against the exact raw body before parsing.
    fn verify(&self, headers: &HeaderMap, body: &[u8]) -> Result<()>;
    fn trace_context(&self, _: &HeaderMap) -> Option<telemetry::TraceContext> {
        None
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackTransport {
    HttpEvents,
    Fixture,
}
#[derive(Clone)]
pub struct SlackIngressSettings {
    surface: String,
    agent: String,
    pub transport: SlackTransport,
    pub verifier: Arc<dyn SlackVerifier>,
    pub delivery: Arc<dyn crate::slack::SlackDelivery>,
}
#[derive(Clone)]
pub struct HttpSettings {
    pub user_message_trigger: String,
    pub web_surface: String,
    pub slack: Option<SlackIngressSettings>,
    pub slack_manifest: Option<SlackManifestConfig>,
}
impl Default for HttpSettings {
    fn default() -> Self {
        Self {
            user_message_trigger: constants::DEFAULT_MESSAGE_TRIGGER.into(),
            web_surface: constants::DEFAULT_WEB_SURFACE.into(),
            slack: None,
            slack_manifest: None,
        }
    }
}
struct HttpState<S> {
    app: Arc<Agent360Harness<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
    slack_connections: Arc<ResolvedSlackConnections>,
}
impl<S> Clone for HttpState<S> {
    fn clone(&self) -> Self {
        Self {
            app: self.app.clone(),
            identity: self.identity.clone(),
            settings: self.settings.clone(),
            slack_connections: self.slack_connections.clone(),
        }
    }
}
#[derive(Debug, Deserialize, Serialize)]
pub struct ChatRequest {
    pub event_id: String,
    pub thread: String,
    pub conversation: Option<String>,
    pub content: Value,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct WebhookRequest {
    pub event_id: String,
    pub payload: Value,
}
struct ApiError(StatusCode, Error);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1.0}))).into_response()
    }
}
impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        Self(StatusCode::BAD_REQUEST, e)
    }
}

pub fn router<S: RunStore + 'static>(
    app: Arc<Agent360Harness<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
) -> Result<Router> {
    router_with_connections(app, identity, settings, ResolvedSlackConnections::default())
}

fn router_with_connections<S: RunStore + 'static>(
    app: Arc<Agent360Harness<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
    slack_connections: ResolvedSlackConnections,
) -> Result<Router> {
    app.validate()?;
    let web = app.surface(&settings.web_surface).ok();
    if web.is_some_and(|surface| surface != &ChatSurface::Web) {
        return Err(Error("configured Web surface has a different kind".into()));
    }
    if (web.is_some() || settings.slack.is_some())
        && !matches!(
            app.trigger(&settings.user_message_trigger)?,
            Trigger::UserMessage
        )
    {
        return Err(Error(
            "chat adapters require a registered message trigger".into(),
        ));
    }
    let mut routes = Router::new()
        .route(
            constants::HEALTH_ROUTE,
            axum::routing::get(|| async { Json(json!({"status":"ok"})) }),
        )
        .route(
            constants::SLACK_MANIFEST_ROUTE,
            axum::routing::get(slack_manifest::<S>),
        )
        .route(constants::WEBHOOK_ROUTE, post(webhook::<S>))
        .route(constants::EVENTS_ROUTE, axum::routing::get(events::<S>))
        .route(constants::RUN_ROUTE, axum::routing::get(inspect::<S>));
    if web.is_some() {
        routes = routes
            .route(constants::CHAT_ROUTE, post(chat::<S>))
            .route(constants::CHAT_STREAM_ROUTE, post(chat_stream::<S>));
    }
    if settings.slack.is_some()
        || slack_connections
            .entries
            .values()
            .any(|s| s.ingress.is_some())
    {
        routes = routes
            .route(constants::SLACK_ROUTE, post(slack_ingress::<S>))
            .route(constants::SLACK_ACTION_ROUTE, post(slack_actions::<S>));
    }
    Ok(routes
        .layer(DefaultBodyLimit::max(constants::MAX_HTTP_BODY))
        .with_state(HttpState {
            app,
            identity,
            settings,
            slack_connections: Arc::new(slack_connections),
        }))
}
async fn slack_manifest<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<impl IntoResponse, ApiError> {
    state
        .identity
        .verify(&headers)
        .map_err(|err| ApiError(StatusCode::UNAUTHORIZED, err))?;
    let agent = state
        .app
        .agent_definition(&key)
        .map_err(|_| ApiError(StatusCode::NOT_FOUND, Error("agent not found".into())))?;
    let config = if state.slack_connections.entries.is_empty() {
        let config = state.settings.slack_manifest.as_ref();
        if config.is_some_and(|config| config.agent() != key) {
            return Err(ApiError(StatusCode::NOT_FOUND, Error("agent has no Slack connection".into())));
        }
        config
    } else {
        let connection = state.slack_connections.entries.get(&key)
            .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, Error("agent has no Slack connection".into())))?;
        if !state.app.has_chat_binding(&key, &connection.surface, &state.settings.user_message_trigger) {
            return Err(ApiError(StatusCode::NOT_FOUND, Error("Slack connection is not enabled for this agent".into())));
        }
        connection.manifest.as_ref()
    }.ok_or_else(|| ApiError(StatusCode::SERVICE_UNAVAILABLE, Error("Slack manifest is unavailable. Configure a transport and an HTTPS origin for HTTP mode.".into())))?;
    if state.app.surface(config.surface()).ok() != Some(&ChatSurface::Slack)
        || !state
            .app
            .has_chat_binding(&key, config.surface(), &state.settings.user_message_trigger)
    {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            Error("Slack is not enabled for this agent on the configured transport".into()),
        ));
    }
    Ok((
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(config.render(agent)?),
    ))
}

async fn dispatch<S: RunStore + 'static>(
    state: HttpState<S>,
    agent: String,
    headers: HeaderMap,
    request: ChatRequest,
) -> std::result::Result<DispatchResult, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let trace = state.identity.trace_context(&headers).map(|c| c.header());
    tokio::task::spawn_blocking(move || {
        state.app.dispatch(
            IncomingEvent {
                trigger: state.settings.user_message_trigger,
                target: Some(agent),
                event_id: request.event_id,
                surface: Some(state.settings.web_surface),
                thread: Some(request.thread),
                conversation: request.conversation,
                payload: request.content,
            },
            &caller,
            trace.as_deref(),
        )
    })
    .await
    .map_err(|_| {
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            Error("execution worker failed".into()),
        )
    })?
    .map_err(Into::into)
}
async fn chat<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(agent): Path<String>,
    headers: HeaderMap,
    Json(request): Json<ChatRequest>,
) -> std::result::Result<Json<DispatchResult>, ApiError> {
    Ok(Json(dispatch(state, agent, headers, request).await?))
}
fn after(headers: &HeaderMap) -> u64 {
    headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}
fn stream(
    result: &DispatchResult,
    after: u64,
) -> Sse<impl futures_util::Stream<Item = std::result::Result<Event, Infallible>> + use<>> {
    let mut events: Vec<_> = result
        .run
        .events
        .iter()
        .filter(|e| e.sequence > after)
        .map(|e| {
            Ok(Event::default()
                .id(e.sequence.to_string())
                .event(constants::STREAM_STEP_EVENT)
                .data(serde_json::to_string(e).expect("event JSON")))
        })
        .collect();
    events.push(Ok(Event::default()
        .event(constants::STREAM_RESULT_EVENT)
        .data(serde_json::to_string(result).expect("result JSON"))));
    Sse::new(futures_util::stream::iter(events))
}
struct LiveStream<S> {
    app: Arc<Agent360Harness<'static, S>>,
    caller: VerifiedCaller,
    event: IncomingEvent,
    task: Option<tokio::task::JoinHandle<Result<DispatchResult>>>,
    queue: std::collections::VecDeque<Event>,
    cursor: u64,
    finished: bool,
}
async fn chat_stream<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(agent): Path<String>,
    headers: HeaderMap,
    Json(request): Json<ChatRequest>,
) -> std::result::Result<Response, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    state.app.get(&agent)?;
    let trace = state.identity.trace_context(&headers).map(|c| c.header());
    let event = IncomingEvent {
        trigger: state.settings.user_message_trigger,
        target: Some(agent),
        event_id: request.event_id,
        surface: Some(state.settings.web_surface),
        thread: Some(request.thread),
        conversation: request.conversation,
        payload: request.content,
    };
    let app = state.app.clone();
    let incoming = event.clone();
    let identity = caller.clone();
    let task =
        tokio::task::spawn_blocking(move || app.dispatch(incoming, &identity, trace.as_deref()));
    let events = futures_util::stream::unfold(
        LiveStream {
            app: state.app,
            caller,
            event,
            task: Some(task),
            queue: std::collections::VecDeque::new(),
            cursor: after(&headers),
            finished: false,
        },
        |mut state| async move {
            loop {
                if let Some(event) = state.queue.pop_front() {
                    return Some((Ok::<_, Infallible>(event), state));
                }
                if state.finished {
                    return None;
                }
                let app = state.app.clone();
                let event = state.event.clone();
                let caller = state.caller.clone();
                let inspected =
                    tokio::task::spawn_blocking(move || app.delivery_run(&event, &caller)).await;
                match inspected.unwrap_or_else(|_| Err(Error("inspection worker failed".into()))) {
                    Ok(Some(run)) => {
                        for e in run.events.iter().filter(|e| e.sequence > state.cursor) {
                            state.queue.push_back(
                                Event::default()
                                    .id(e.sequence.to_string())
                                    .event(constants::STREAM_STEP_EVENT)
                                    .data(serde_json::to_string(e).expect("event JSON")),
                            );
                        }
                        state.cursor = state
                            .cursor
                            .max(run.events.last().map(|e| e.sequence).unwrap_or(0));
                    }
                    Ok(None) => {}
                    Err(_) => {
                        state.queue.push_back(
                            Event::default()
                                .event(constants::STREAM_ERROR_EVENT)
                                .data("execution inspection failed"),
                        );
                        state.finished = true;
                    }
                }
                if state.task.as_ref().is_some_and(|task| task.is_finished()) {
                    let result = state.task.take().expect("running task").await;
                    match result {
                        Ok(Ok(result)) => {
                            for e in result
                                .run
                                .events
                                .iter()
                                .filter(|e| e.sequence > state.cursor)
                            {
                                state.queue.push_back(
                                    Event::default()
                                        .id(e.sequence.to_string())
                                        .event(constants::STREAM_STEP_EVENT)
                                        .data(serde_json::to_string(e).expect("event JSON")),
                                );
                            }
                            state.queue.push_back(
                                Event::default()
                                    .event(constants::STREAM_RESULT_EVENT)
                                    .data(serde_json::to_string(&result).expect("result JSON")),
                            );
                        }
                        _ => state.queue.push_back(
                            Event::default()
                                .event(constants::STREAM_ERROR_EVENT)
                                .data("execution failed"),
                        ),
                    }
                    state.finished = true;
                }
                if state.queue.is_empty() {
                    tokio::time::sleep(std::time::Duration::from_millis(constants::STREAM_POLL_MS))
                        .await;
                }
            }
        },
    );
    Ok(Sse::new(events).into_response())
}
async fn webhook<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(trigger): Path<String>,
    headers: HeaderMap,
    Json(request): Json<WebhookRequest>,
) -> std::result::Result<Json<DispatchResult>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    if !matches!(state.app.trigger(&trigger)?, Trigger::Webhook) {
        return Err(Error("webhook endpoint requires a Webhook trigger".into()).into());
    }
    let trace = state.identity.trace_context(&headers).map(|c| c.header());
    let result = tokio::task::spawn_blocking(move || {
        state.app.dispatch(
            IncomingEvent {
                trigger,
                event_id: request.event_id,
                target: None,
                surface: None,
                thread: None,
                conversation: None,
                payload: request.payload,
            },
            &caller,
            trace.as_deref(),
        )
    })
    .await
    .map_err(|_| {
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            Error("execution worker failed".into()),
        )
    })??;
    Ok(Json(result))
}
async fn events<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(run): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Response, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let app = state.app.clone();
    let run = tokio::task::spawn_blocking(move || app.graph_run(&run))
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                Error("inspection worker failed".into()),
            )
        })??;
    if run.context.caller != caller.id() {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            Error("run not found in caller scope".into()),
        ));
    }
    Ok(stream(
        &DispatchResult {
            conversation: run.context.conversation.clone(),
            run,
            messages: vec![],
        },
        after(&headers),
    )
    .into_response())
}
/// Serve an application-owned listener. TLS/proxy/auth settings belong to the host.
pub async fn serve(listener: tokio::net::TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(listener, router).await
}

async fn inspect<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(run): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<agent360_sdk::GraphRun>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let app = state.app.clone();
    let run = tokio::task::spawn_blocking(move || app.graph_run(&run))
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                Error("inspection worker failed".into()),
            )
        })??;
    if run.context.caller != caller.id() {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            Error("run not found in caller scope".into()),
        ));
    }
    Ok(Json(run))
}

#[derive(Deserialize)]
struct SlackEnvelope {
    team_id: String,
    event_id: String,
    event: SlackBody,
}
#[derive(Deserialize)]
struct SlackBody {
    #[serde(rename = "type")]
    kind: String,
    user: Option<String>,
    channel: Option<String>,
    ts: Option<String>,
    thread_ts: Option<String>,
    text: Option<String>,
    bot_id: Option<String>,
    subtype: Option<String>,
}
async fn slack_ingress<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(path): Path<(String, String)>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> std::result::Result<Json<Value>, ApiError> {
    let settings = slack_http_settings(&state, &path.0, Some(&path.1))?;
    settings
        .verifier
        .verify(&headers, &body)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let value =
        serde_json::from_slice(&body).map_err(|_| Error("invalid Slack envelope".into()))?;
    let trace = settings.verifier.trace_context(&headers);
    let result = tokio::time::timeout(
        slack_accept_budget(),
        accept_slack_event(
            state.app,
            state.settings.user_message_trigger,
            path,
            value,
            trace,
            settings.delivery,
        ),
    )
    .await
    .map_err(|_| slack_accept_timeout())??;
    Ok(Json(result))
}

fn slack_http_settings<S>(
    state: &HttpState<S>,
    surface: &str,
    agent: Option<&str>,
) -> std::result::Result<SlackIngressSettings, ApiError> {
    if state.slack_connections.entries.is_empty() {
        return state
            .settings
            .slack
            .as_ref()
            .filter(|settings| {
                settings.surface == surface && agent.is_none_or(|owner| settings.agent == owner)
            })
            .cloned()
            .ok_or_else(slack_not_configured);
    }
    state
        .slack_connections
        .by_surface(surface)
        .filter(|(owner, _)| agent.is_none_or(|agent| *owner == agent))
        .and_then(|(_, connection)| connection.ingress.clone())
        .ok_or_else(slack_not_configured)
}

fn slack_not_configured() -> ApiError {
    ApiError(
        StatusCode::NOT_FOUND,
        Error("Slack ingress is not configured".into()),
    )
}
fn slack_accept_budget() -> std::time::Duration {
    std::time::Duration::from_millis(constants::SLACK_ACCEPT_MILLIS)
}
fn slack_accept_timeout() -> ApiError {
    ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        Error("Slack acceptance deadline exceeded".into()),
    )
}

async fn accept_slack_event<S: RunStore + 'static>(
    app: Arc<Agent360Harness<'static, S>>,
    trigger: String,
    (surface, agent): (String, String),
    value: Value,
    trace: Option<telemetry::TraceContext>,
    delivery: Arc<dyn crate::slack::SlackDelivery>,
) -> Result<Value> {
    if app.surface(&surface)? != &ChatSurface::Slack {
        return Err(Error("Slack surface is not registered".into()));
    }
    app.get(&agent)?;
    if value["type"] == "url_verification" {
        let challenge = value["challenge"]
            .as_str()
            .ok_or_else(|| Error("Slack challenge missing".into()))?;
        return Ok(json!({"challenge":challenge}));
    }
    if value["type"] != "event_callback" {
        return Ok(json!({"ok":true,"ignored":true}));
    }
    let envelope: SlackEnvelope =
        serde_json::from_value(value).map_err(|_| Error("invalid Slack event payload".into()))?;
    if !delivery.accepts(&surface, &envelope.team_id) {
        return Err(Error("Slack installation is not configured".into()));
    }
    if envelope.event.kind != "message"
        || envelope.event.bot_id.is_some()
        || envelope.event.subtype.is_some()
    {
        return Ok(json!({"ok":true,"ignored":true}));
    }
    tokio::task::spawn_blocking(move || {
        let user = envelope
            .event
            .user
            .ok_or_else(|| Error("Slack user missing".into()))?;
        let caller = app.resolve_surface_user(&surface, &envelope.team_id, &user)?;
        let thread = envelope
            .event
            .thread_ts
            .or(envelope.event.ts)
            .ok_or_else(|| Error("Slack thread missing".into()))?;
        let channel = envelope
            .event
            .channel
            .ok_or_else(|| Error("Slack channel missing".into()))?;
        let mapping = serde_json::to_string(&(&envelope.team_id, &channel, &thread))
            .map_err(|e| Error(e.to_string()))?;
        let incoming = IncomingEvent {
            trigger: trigger.clone(),
            event_id: envelope.event_id.clone(),
            target: Some(agent.clone()),
            surface: Some(surface.clone()),
            thread: Some(mapping),
            conversation: None,
            payload: json!(
                envelope
                    .event
                    .text
                    .clone()
                    .ok_or_else(|| Error("Slack text missing".into()))?
            ),
        };
        let message = crate::slack::SlackMessage {
            event_id: envelope.event_id.clone(),
            team: envelope.team_id,
            external_user: user,
            channel,
            thread,
            agent,
            content: incoming.payload.clone(),
        };
        delivery.claim_event(&message)?;
        let trace_header = trace.as_ref().map(telemetry::TraceContext::header);
        let accepted = app.enqueue_event(incoming, &caller, trace_header.as_deref())?;
        let work = crate::slack::SlackWork {
            run_id: accepted.run.id.clone(),
            surface,
            trigger,
            message,
        };
        if !delivery.record_work(work.clone())? {
            let adapter = crate::slack::SlackAdapter {
                surface: work.surface,
                trigger: work.trigger,
            };
            tokio::task::spawn_blocking(move || {
                adapter.handle(
                    &app,
                    work.message,
                    &caller,
                    trace.as_ref(),
                    delivery.as_ref(),
                )
            });
        }
        Ok(json!({"ok":true,"run_id":accepted.run.id,"status":accepted.run.status}))
    })
    .await
    .map_err(|_| Error("Slack acceptance worker failed".into()))?
}

fn drain_slack<S: RunStore>(
    app: &Agent360Harness<'_, S>,
    delivery: &dyn crate::slack::SlackDelivery,
) -> Result<()> {
    let mut count = 0;
    for work in delivery.pending_work()? {
        let run = app.graph_run(&work.run_id)?;
        if run.status == agent360_core::RunStatus::WaitingForApproval {
            request_slack_approvals(app, delivery, &work.message, &run, 0)?;
            continue;
        }
        if matches!(
            run.status,
            agent360_core::RunStatus::Failed | agent360_core::RunStatus::Cancelled
        ) {
            delivery.finish_work(&work.run_id)?;
            count += 1;
        } else {
            let caller = app.resolve_surface_user(
                &work.surface,
                &work.message.team,
                &work.message.external_user,
            )?;
            let adapter = crate::slack::SlackAdapter {
                surface: work.surface,
                trigger: work.trigger,
            };
            if let Ok(done) = adapter.handle(app, work.message, &caller, None, delivery)
                && done.run.status == agent360_core::RunStatus::Succeeded
            {
                delivery.finish_work(&work.run_id)?;
                count += 1;
            }
        }
        if count >= constants::SLACK_WORK_BATCH {
            break;
        }
    }
    Ok(())
}
fn request_slack_approvals<S: RunStore>(
    app: &Agent360Harness<'_, S>,
    delivery: &dyn crate::slack::SlackDelivery,
    message: &crate::slack::SlackMessage,
    run: &agent360_sdk::GraphRun,
    depth: usize,
) -> Result<()> {
    if depth >= constants::SLACK_WORK_BATCH {
        return Err(Error("Slack approval nesting limit exceeded".into()));
    }
    for (step, record) in &run.steps {
        if record
            .approval
            .as_ref()
            .is_some_and(|approval| approval.decision.is_none())
        {
            let _ = delivery.request_approval(message, &run.id, step);
        }
        if let Some(child) = &record.pending_child {
            let child = app.graph_run(child)?;
            if child.status == agent360_core::RunStatus::WaitingForApproval {
                request_slack_approvals(app, delivery, message, &child, depth + 1)?;
            }
        }
    }
    Ok(())
}
/// Start a listener from the configured harness, without an SDK -> server dependency.
pub async fn serve_app<S: RunStore + 'static>(
    app: Arc<Agent360Harness<'static, S>>,
    listener: tokio::net::TcpListener,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
) -> Result<()> {
    let service = router(app, identity, settings)?;
    serve(listener, service)
        .await
        .map_err(|e| Error(e.to_string()))
}

/// Concrete Axum adapter configuration for the SDK's inherent start_api entry point.
pub struct ApiConfig {
    pub listen: std::net::SocketAddr,
    pub identity: Arc<dyn IdentityVerifier>,
    pub http: HttpSettings,
    slack_connections: Option<(SlackConnections, Arc<dyn agent360_core::StateStore>)>,
    pub scheduling: bool,
}
impl ApiConfig {
    pub fn new(listen: std::net::SocketAddr, identity: Arc<dyn IdentityVerifier>) -> Self {
        Self {
            listen,
            identity,
            http: HttpSettings::default(),
            slack_connections: None,
            scheduling: true,
        }
    }
    pub fn with_http(mut self, http: HttpSettings) -> Self {
        self.http = http;
        self
    }
    pub fn with_slack_connections(
        mut self,
        connections: SlackConnections,
        store: Arc<dyn agent360_core::StateStore>,
    ) -> Self {
        self.slack_connections = Some((connections, store));
        self
    }
}
impl SlackIngressSettings {
    pub fn http_events(
        surface: impl Into<String>,
        agent: impl Into<String>,
        secret: impl Into<String>,
        delivery: Arc<dyn crate::slack::SlackDelivery>,
    ) -> Result<Self> {
        Ok(Self {
            surface: surface.into(),
            agent: agent.into(),
            transport: SlackTransport::HttpEvents,
            verifier: Arc::new(crate::slack_auth::SlackSigningVerifier::new(secret)?),
            delivery,
        })
    }
    pub fn fixture(
        surface: impl Into<String>,
        agent: impl Into<String>,
        verifier: Arc<dyn SlackVerifier>,
        delivery: Arc<dyn crate::slack::SlackDelivery>,
    ) -> Self {
        Self {
            surface: surface.into(),
            agent: agent.into(),
            transport: SlackTransport::Fixture,
            verifier,
            delivery,
        }
    }
}
impl<S: RunStore + 'static> agent360_sdk::ApiAdapter<Agent360Harness<'static, S>> for ApiConfig {
    async fn start(mut self, application: Agent360Harness<'static, S>) -> Result<()> {
        let app = Arc::new(application);
        let listener = tokio::net::TcpListener::bind(self.listen)
            .await
            .map_err(|e| Error(e.to_string()))?;
        if self
            .http
            .slack
            .as_ref()
            .is_some_and(|slack| slack.transport == SlackTransport::HttpEvents)
            && self
                .http
                .slack_manifest
                .as_ref()
                .is_some_and(SlackManifestConfig::is_socket)
        {
            return Err(Error(
                "Slack manifest mode must match the configured live Slack transport".into(),
            ));
        }
        let mut resolved = if let Some((connections, store)) = self.slack_connections.take() {
            if self.http.slack.is_some() || self.http.slack_manifest.is_some() {
                return Err(Error(
                    "use registered agent Slack connections or the low-level single-agent router settings"
                        .into(),
                ));
            }
            connections.validate(&app, &self.http.user_message_trigger)?;
            let application = app.application_key().to_owned();
            tokio::task::spawn_blocking(move || connections.resolve(store, &application))
                .await
                .map_err(|_| Error("Slack connection configuration worker failed".into()))??
        } else {
            ResolvedSlackConnections::default()
        };
        let maintenance_app = app.clone();
        let socket_app = app.clone();
        let socket_trigger = self.http.user_message_trigger.clone();
        let sockets = std::mem::take(&mut resolved.sockets);
        let mut slack_delivery: Vec<_> = sockets
            .iter()
            .map(|(_, delivery)| delivery.clone())
            .collect();
        slack_delivery.extend(resolved.entries.values().filter_map(|route| {
            route
                .ingress
                .as_ref()
                .map(|ingress| ingress.delivery.clone())
        }));
        slack_delivery.extend(
            self.http
                .slack
                .as_ref()
                .map(|settings| settings.delivery.clone()),
        );
        let router = router_with_connections(app.clone(), self.identity, self.http, resolved)?;
        let startup_delivery = slack_delivery.clone();
        tokio::task::spawn_blocking(move || {
            for delivery in startup_delivery {
                delivery.validate_connection()?;
            }
            app.resume_pending()
        })
        .await
        .map_err(|_| Error("API startup worker failed".into()))??;
        let (stop, mut stop_rx) = tokio::sync::watch::channel(false);
        let mut http_stop = stop_rx.clone();
        let serving = async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    let _ = http_stop.changed().await;
                })
                .await
                .map_err(|_| Error("API listener failed".into()))
        };
        let socket = async move {
            let mut sessions: futures_util::stream::FuturesUnordered<_> = sockets
                .into_iter()
                .map(|(config, delivery)| {
                    let stop = stop_rx.clone();
                    let app = socket_app.clone();
                    let trigger = socket_trigger.clone();
                    async move {
                        config
                            .run(stop, |kind, payload| {
                                let app = app.clone();
                                let path = (config.surface.clone(), config.agent.clone());
                                let trigger = trigger.clone();
                                let delivery = delivery.clone();
                                async move {
                                    if kind == "interactive" {
                                        accept_slack_action(app, path.0, payload, delivery).await
                                    } else {
                                        accept_slack_event(
                                            app, trigger, path, payload, None, delivery,
                                        )
                                        .await
                                        .map(|_| ())
                                    }
                                }
                            })
                            .await
                    }
                })
                .collect();
            use futures_util::StreamExt;
            if sessions.is_empty() {
                let _ = stop_rx.changed().await;
            }
            while let Some(result) = sessions.next().await {
                result?;
            }
            Ok(())
        };
        let maintenance = async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(
                    constants::MAINTENANCE_SECONDS,
                ))
                .await;
                for delivery in &slack_delivery {
                    let app = maintenance_app.clone();
                    let delivery = delivery.clone();
                    tokio::task::spawn_blocking(move || drain_slack(&app, delivery.as_ref()))
                        .await
                        .map_err(|_| Error("Slack delivery worker failed".into()))??;
                }
                if self.scheduling {
                    let app = maintenance_app.clone();
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| Error(e.to_string()))?
                        .as_secs() as i64;
                    tokio::task::spawn_blocking(move || app.tick(now))
                        .await
                        .map_err(|_| Error("scheduler worker failed".into()))??;
                }
            }
            #[allow(unreachable_code)]
            Ok::<(), Error>(())
        };
        tokio::pin!(serving, socket);
        tokio::select! {
            result = &mut serving => result,
            result = &mut socket => result,
            result = maintenance => result,
            signal = shutdown_signal() => {
                signal.map_err(|_| Error("API shutdown signal failed".into()))?;
                let _ = stop.send(true);
                let _ = tokio::time::timeout(std::time::Duration::from_secs(constants::API_SHUTDOWN_SECONDS), async {
                    tokio::join!(&mut serving, &mut socket)
                }).await;
                Ok(())
            }
        }
    }
}

async fn shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}

async fn slack_actions<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(surface): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> std::result::Result<Json<Value>, ApiError> {
    let settings = slack_http_settings(&state, &surface, None)?;
    settings
        .verifier
        .verify(&headers, &body)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let form: std::collections::BTreeMap<String, String> = serde_urlencoded::from_bytes(&body)
        .map_err(|_| Error("invalid Slack action encoding".into()))?;
    let payload = serde_json::from_str(
        form.get("payload")
            .ok_or_else(|| Error("Slack action payload missing".into()))?,
    )
    .map_err(|_| Error("invalid Slack action JSON".into()))?;
    tokio::time::timeout(
        slack_accept_budget(),
        accept_slack_action(state.app, surface, payload, settings.delivery),
    )
    .await
    .map_err(|_| slack_accept_timeout())??;
    Ok(Json(json!({"ok":true})))
}

async fn accept_slack_action<S: RunStore + 'static>(
    app: Arc<Agent360Harness<'static, S>>,
    surface: String,
    payload: Value,
    delivery: Arc<dyn crate::slack::SlackDelivery>,
) -> Result<()> {
    if payload["type"] != "block_actions" {
        return Ok(());
    }
    tokio::task::spawn_blocking(move || {
        let team = payload["team"]["id"]
            .as_str()
            .ok_or_else(|| Error("Slack team missing".into()))?;
        if !delivery.accepts(&surface, team) {
            return Err(Error("Slack installation is not configured".into()));
        }
        let external = payload["user"]["id"]
            .as_str()
            .ok_or_else(|| Error("Slack user missing".into()))?;
        let caller = app.resolve_surface_user(&surface, team, external)?;
        let action = payload["actions"]
            .as_array()
            .and_then(|a| a.first())
            .ok_or_else(|| Error("Slack action missing".into()))?;
        let allow = match action["action_id"].as_str() {
            Some(constants::APPROVE_ACTION) => true,
            Some(constants::DENY_ACTION) => false,
            _ => return Err(Error("unsupported Slack action".into())),
        };
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Target {
            run_id: String,
            step: String,
        }
        let target: Target = serde_json::from_str(
            action["value"]
                .as_str()
                .ok_or_else(|| Error("Slack action target missing".into()))?,
        )
        .map_err(|_| Error("invalid Slack action target".into()))?;
        let mut root = app.graph_run(&target.run_id)?;
        for _ in 0..constants::SLACK_WORK_BATCH {
            let Some(parent) = root.context.parent_run else {
                break;
            };
            root = app.graph_run(&parent)?;
        }
        if root.context.parent_run.is_some() || !delivery.owns_run(&root.id)? {
            return Err(Error(
                "Slack approval is outside the configured installation".into(),
            ));
        }
        if let Err(error) = app.decide(&target.run_id, &target.step, &caller, allow) {
            let saved = app.graph_run(&target.run_id)?;
            let user = app.ensure_user(&caller)?;
            let duplicate = saved
                .steps
                .get(&target.step)
                .and_then(|step| step.approval.as_ref())
                .is_some_and(|approval| {
                    approval.reviewer == caller.id()
                        && approval.decision == Some(allow)
                        && approval.decided_by.as_deref() == Some(&user.id)
                });
            return if duplicate { Ok(()) } else { Err(error) };
        }
        tokio::task::spawn_blocking(move || app.resume_workflow(&target.run_id));
        Ok(())
    })
    .await
    .map_err(|_| Error("approval worker failed".into()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slack_connection::ResolvedSlackConnection;
    use agent360_storage::MemoryRunStore;
    use std::collections::BTreeMap;

    struct LocalIdentity;
    impl IdentityVerifier for LocalIdentity {
        fn verify(&self, _: &HeaderMap) -> Result<VerifiedCaller> {
            VerifiedCaller::new("local")
        }
    }
    struct FixtureDelivery;
    impl crate::slack::SlackDelivery for FixtureDelivery {
        fn deliver(&self, _: &str, _: &str, _: &Value, _: &str) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn scoped_callback_routes_do_not_select_another_agents_verifier_or_reply_client() {
        let sales = SlackIngressSettings::http_events(
            "sales-slack",
            "sales",
            "sales-key",
            Arc::new(FixtureDelivery),
        )
        .unwrap();
        let hr = SlackIngressSettings::http_events(
            "hr-slack",
            "hr",
            "hr-key",
            Arc::new(FixtureDelivery),
        )
        .unwrap();
        let connection = |surface: &str, ingress| ResolvedSlackConnection {
            surface: surface.into(),
            manifest: None,
            ingress: Some(ingress),
        };
        let state = HttpState {
            app: Arc::new(Agent360Harness::new(MemoryRunStore::default())),
            identity: Arc::new(LocalIdentity),
            settings: HttpSettings::default(),
            slack_connections: Arc::new(ResolvedSlackConnections {
                entries: BTreeMap::from([
                    ("sales".into(), connection("sales-slack", sales.clone())),
                    ("hr".into(), connection("hr-slack", hr.clone())),
                ]),
                sockets: vec![],
            }),
        };
        let resolve = |surface, agent| slack_http_settings(&state, surface, agent).ok().unwrap();
        let sales_route = resolve("sales-slack", Some("sales"));
        let hr_action = resolve("hr-slack", None);
        assert!(Arc::ptr_eq(&sales_route.verifier, &sales.verifier));
        assert!(Arc::ptr_eq(&hr_action.verifier, &hr.verifier));
        assert!(!Arc::ptr_eq(&sales_route.delivery, &hr_action.delivery));
        assert!(slack_http_settings(&state, "sales-slack", Some("hr")).is_err());
        assert!(slack_http_settings(&state, "hr-slack", Some("sales")).is_err());
    }
}
