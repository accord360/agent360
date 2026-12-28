//! HTTP is an adapter: identity is verified by caller-installed host code.
use crate::incoming::api::{
    constants,
    slack_connection::{ResolvedSlackConnections, SlackConnections},
    slack_manifest::SlackManifestConfig,
};
use agent360_application::{
    Application, ChatSurface, DispatchResult, IncomingEvent, Trigger, VerifiedCaller,
};
use agent360_core::{Error, Operation, Result, RunStore, telemetry};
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

const INTERNAL_TRACE: &str = "x-agent360-internal-traceparent";

fn request_trace(
    headers: &HeaderMap,
    trusted: Option<telemetry::TraceContext>,
) -> Option<telemetry::TraceContext> {
    trusted.or_else(|| {
        headers
            .get(INTERNAL_TRACE)?
            .to_str()
            .ok()
            .and_then(telemetry::TraceContext::parse)
    })
}

async fn observe_request(
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let admin = request.uri().path().starts_with("/v1/admin/");
    let mut operation = telemetry::Operation::start(if admin {
        telemetry::ADMIN
    } else {
        telemetry::HTTP
    });
    let trace = operation.context();
    // Always replace this internal propagation header, never trust a caller-supplied value.
    request.headers_mut().insert(
        INTERNAL_TRACE,
        trace.header().parse().expect("valid trace header"),
    );
    let route = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|path| path.as_str())
        .unwrap_or("unmatched")
        .to_owned();
    let method = match request.method().as_str() {
        "GET" => "GET",
        "POST" => "POST",
        "PUT" => "PUT",
        "DELETE" => "DELETE",
        "PATCH" => "PATCH",
        "OPTIONS" => "OPTIONS",
        "HEAD" => "HEAD",
        _ => "OTHER",
    };
    let mut response = operation.in_context(next.run(request)).await;
    if admin {
        response.headers_mut().insert(
            "x-agent360-trace-id",
            trace.trace_id.parse().expect("generated hex"),
        );
    }
    let status = response.status();
    if status.is_success() || status.is_redirection() {
        operation.success();
    } else if status.is_client_error() {
        operation.outcome(telemetry::REJECTED);
        operation.reason(match status.as_u16() {
            401 => telemetry::Reason::Unauthorized,
            403 => telemetry::Reason::Forbidden,
            _ => telemetry::Reason::HttpClient,
        });
    } else {
        operation.reason(telemetry::Reason::HttpServer);
    }
    operation.span().in_scope(|| {
        tracing::info!(
            method,
            route,
            status = status.as_u16(),
            "HTTP response headers ready"
        )
    });
    response
}

mod admin;
pub mod server;
pub use admin::StudioAccess;
pub trait IdentityVerifier: Send + Sync {
    /// Explicit, project-scoped grants for typed custom routes. Denied by default.
    fn allows_route(&self, _: &VerifiedCaller, _application: &str, _permission: &str) -> bool {
        false
    }
    fn webhook_auth_method(&self) -> Option<&'static str> {
        None
    }
    fn external_test_inference(&self, _: &HeaderMap) -> bool {
        false
    }
    fn studio_access(&self, _: &HeaderMap) -> Option<StudioAccess> {
        None
    }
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
    playground: Arc<admin::Tests>,
    app: Arc<Application<'static, S>>,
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
            playground: self.playground.clone(),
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
        if e.0 == "operation denied" {
            return Self(StatusCode::FORBIDDEN, e);
        }
        Self(StatusCode::BAD_REQUEST, e)
    }
}

pub fn router<S: RunStore + 'static>(
    app: Arc<Application<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
) -> Result<Router> {
    router_with_connections(app, identity, settings, ResolvedSlackConnections::default())
}

fn router_with_connections<S: RunStore + 'static>(
    app: Arc<Application<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
    slack_connections: ResolvedSlackConnections,
) -> Result<Router> {
    Ok(
        standard_routes(app, identity, settings, slack_connections, true, None)?
            .layer(axum::middleware::from_fn(observe_request))
            .layer(DefaultBodyLimit::max(constants::MAX_HTTP_BODY)),
    )
}

fn standard_routes<S: RunStore + 'static>(
    app: Arc<Application<'static, S>>,
    identity: Arc<dyn IdentityVerifier>,
    settings: HttpSettings,
    slack_connections: ResolvedSlackConnections,
    admin: bool,
    server: Option<server::ServerSettings>,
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
    let mut external = if admin {
        admin::routes::<S>().route("/v1/operator", post(operator::<S>))
    } else {
        Router::new()
    };
    let mut routes = Router::new()
        .route("/v1/metrics", axum::routing::get(metrics::<S>))
        .route(
            constants::HEALTH_ROUTE,
            axum::routing::get(|State(state): State<HttpState<S>>| async move {
                if matches!(
                    crate::observability::spawn_blocking(move || state.app.release_ready()).await,
                    Ok(Ok(()))
                ) {
                    (StatusCode::OK, Json(json!({"status":"ok"})))
                } else {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        Json(json!({"status":"unavailable"})),
                    )
                }
            }),
        );
    external = external
        .route(
            constants::SLACK_MANIFEST_ROUTE,
            axum::routing::get(slack_manifest::<S>),
        )
        .route(constants::WEBHOOK_ROUTE, post(webhook::<S>));
    routes = routes
        .route(
            "/v1/runs/{run}/observation",
            axum::routing::get(observation::<S>),
        )
        .route(
            "/v1/runs/{run}/output",
            axum::routing::get(output_page::<S>),
        )
        .route(constants::EVENTS_ROUTE, axum::routing::get(events::<S>))
        .route(constants::RUN_ROUTE, axum::routing::get(inspect::<S>))
        .route(
            "/v1/runs/{run}/tool-questions",
            axum::routing::get(tool_questions::<S>).post(answer_tool::<S>),
        )
        .route("/v1/runs/{run}/cancel", post(cancel::<S>))
        .route("/v1/runs/{run}/children", axum::routing::get(children::<S>))
        .route(
            "/v1/runs/{run}/children/{child}/retry",
            post(retry_child::<S>),
        );
    if web.is_some() {
        routes = routes
            .route("/v1/chat/actions", post(message_action::<S>))
            .route("/v1/chat/connections", post(connect_callback::<S>))
            .route(constants::CHAT_ROUTE, post(chat::<S>))
            .route(constants::CHAT_STREAM_ROUTE, post(chat_stream::<S>));
    }
    if settings.slack.is_some()
        || slack_connections
            .entries
            .values()
            .any(|s| s.ingress.is_some())
    {
        external = external
            .route(constants::SLACK_ROUTE, post(slack_ingress::<S>))
            .route(constants::SLACK_ACTION_ROUTE, post(slack_actions::<S>));
    }
    let state = HttpState {
        playground: Arc::default(),
        app,
        identity,
        settings,
        slack_connections: Arc::new(slack_connections),
    };
    // Signed ingress and Studio retain their own verification protocols.
    if let Some(server) = server {
        let application = Arc::from(state.app.application_key());
        let mut public = state.clone();
        public.identity = Arc::new(server::Checked);
        let routes = server.wrap(routes.with_state(public), application)?;
        Ok(routes.merge(external.with_state(state)))
    } else {
        Ok(routes.merge(external).with_state(state))
    }
}

async fn metrics<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> std::result::Result<impl IntoResponse, ApiError> {
    state
        .identity
        .verify(&headers)
        .map_err(|err| ApiError(StatusCode::UNAUTHORIZED, err))?;
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        telemetry::metrics::render(),
    ))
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
        if !state.app.has_chat_triggered_workflow(&key, &connection.surface, &state.settings.user_message_trigger) {
            return Err(ApiError(StatusCode::NOT_FOUND, Error("Slack connection is not enabled for this agent".into())));
        }
        connection.manifest.as_ref()
    }.ok_or_else(|| ApiError(StatusCode::SERVICE_UNAVAILABLE, Error("Slack manifest is unavailable. Configure a transport and an HTTPS origin for HTTP mode.".into())))?;
    if state.app.surface(config.surface()).ok() != Some(&ChatSurface::Slack)
        || !state.app.has_chat_triggered_workflow(
            &key,
            config.surface(),
            &state.settings.user_message_trigger,
        )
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
    let trace = request_trace(&headers, state.identity.trace_context(&headers)).map(|c| c.header());
    crate::observability::spawn_blocking(move || {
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstTurn {
    content: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ChatInput {
    Explicit(ChatRequest),
    First(FirstTurn),
}

async fn chat<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(agent): Path<String>,
    headers: HeaderMap,
    Json(request): Json<ChatInput>,
) -> std::result::Result<Response, ApiError> {
    use crate::incoming::{chat_summary, new_id};
    match request {
        ChatInput::Explicit(request) => {
            Ok(Json(dispatch(state, agent, headers, request).await?).into_response())
        }
        ChatInput::First(first) => {
            if first.content.trim().is_empty() {
                return Err(Error("content must not be blank".into()).into());
            }
            let event_id = new_id();
            let thread = new_id();
            let request = ChatRequest {
                event_id: event_id.clone(),
                thread: thread.clone(),
                conversation: None,
                content: Value::String(first.content),
            };
            let result = dispatch(state, agent, headers, request).await?;
            Ok(Json(chat_summary(&event_id, &thread, &result)).into_response())
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageAction {
    thread: String,
    token: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateAction {
    thread: String,
    state: String,
    response: String,
}
async fn connect_callback<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(action): Json<PrivateAction>,
) -> std::result::Result<StatusCode, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    crate::observability::spawn_blocking(move || {
        state.app.connect_callback(
            &caller,
            &state.settings.web_surface,
            &action.thread,
            &action.state,
            &action.response,
        )
    })
    .await
    .ok()
    .and_then(Result::ok)
    .ok_or_else(|| {
        ApiError(
            StatusCode::FORBIDDEN,
            Error("connection action denied".into()),
        )
    })?;
    Ok(StatusCode::NO_CONTENT)
}
async fn message_action<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(action): Json<MessageAction>,
) -> std::result::Result<StatusCode, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    crate::observability::spawn_blocking(move || {
        state.app.message_action(
            &caller,
            &state.settings.web_surface,
            &action.thread,
            &action.token,
        )
    })
    .await
    .ok()
    .and_then(Result::ok)
    .ok_or_else(|| ApiError(StatusCode::FORBIDDEN, Error("message action denied".into())))?;
    Ok(StatusCode::NO_CONTENT)
}
fn after(headers: &HeaderMap) -> u64 {
    headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}
fn stream<S: RunStore + 'static>(
    app: Arc<Application<'static, S>>,
    caller: VerifiedCaller,
    result: &DispatchResult,
    after: u64,
) -> Sse<impl futures_util::Stream<Item = std::result::Result<Event, Infallible>> + use<S>> {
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
    let id = result.run.id.clone();
    Sse::new(futures_util::stream::iter(events.into_iter().take_while(
        move |_| {
            app.authorize(&caller, Operation::SubscribeRun(id.clone()))
                .is_ok()
        },
    )))
}
struct LiveStream<S> {
    app: Arc<Application<'static, S>>,
    caller: VerifiedCaller,
    subscription: Operation,
    event: IncomingEvent,
    task: Option<tokio::task::JoinHandle<Result<DispatchResult>>>,
    progress: super::progress::LiveProgress,
    queue: std::collections::VecDeque<Event>,
    cursor: u64,
    finished: bool,
    announced_run: bool,
    content_cursor: usize,
}
impl<S: RunStore + 'static> LiveStream<S> {
    async fn content(&mut self, run: &agent360_application::GraphRun) -> bool {
        if !run.context.content_stream {
            return true;
        }
        let app = self.app.clone();
        let caller = self.caller.clone();
        let id = run.id.clone();
        let cursor = self.content_cursor;
        match crate::observability::spawn_blocking(move || app.message_frames(&caller, &id, cursor))
            .await
        {
            Ok(Ok(frames)) => {
                for frame in frames {
                    self.content_cursor += 1;
                    self.queue
                        .push_back(Event::default().event("reply").data(frame.to_string()));
                }
                true
            }
            _ => {
                self.queue.push_back(
                    Event::default()
                        .event("reply_interrupted")
                        .data("unavailable"),
                );
                self.finished = true;
                false
            }
        }
    }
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
    let subscription = Operation::SubscribeChat {
        agent: agent.clone(),
        surface: state.settings.web_surface.clone(),
        thread: request.thread.clone(),
    };
    state.app.authorize(&caller, subscription.clone())?;
    state.app.get(&agent)?;
    let trace = request_trace(&headers, state.identity.trace_context(&headers)).map(|c| c.header());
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
    let (observer, progress) = super::progress::channel();
    let task = crate::observability::spawn_blocking(move || {
        app.dispatch_stream(incoming, &identity, trace.as_deref(), Some(observer))
    });
    let events = futures_util::stream::unfold(
        LiveStream {
            app: state.app,
            caller,
            subscription,
            event,
            task: Some(task),
            progress,
            queue: std::collections::VecDeque::new(),
            cursor: after(&headers),
            finished: false,
            announced_run: false,
            content_cursor: headers
                .get("x-agent360-content-after")
                .and_then(|s| s.to_str().ok()?.parse().ok())
                .unwrap_or(0),
        },
        |mut state| async move {
            loop {
                if state
                    .app
                    .authorize(&state.caller, state.subscription.clone())
                    .is_err()
                {
                    return None;
                }
                state.progress.drain(&mut state.queue);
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
                    crate::observability::spawn_blocking(move || app.delivery_run(&event, &caller))
                        .await;
                match inspected.unwrap_or_else(|_| Err(Error("inspection worker failed".into()))) {
                    Ok(Some(run)) => {
                        if !state.content(&run).await {
                            continue;
                        }
                        if !state.announced_run {
                            state.announced_run = true;
                            state.queue.push_back(Event::default().event("run").data(json!({"run_id":run.id,"deadline_unix_ms":run.context.deadline_unix_ms}).to_string()));
                        }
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
                    state.progress.drain(&mut state.queue);
                    match result {
                        Ok(Ok(result)) => {
                            if !state.content(&result.run).await {
                                continue;
                            }
                            if state.content_cursor > 0
                                && result.run.status != agent360_core::RunStatus::Succeeded
                            {
                                state.queue.push_back(
                                    Event::default()
                                        .event("reply_interrupted")
                                        .data("incomplete"),
                                );
                            }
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
    let trace = request_trace(&headers, state.identity.trace_context(&headers)).map(|c| c.header());
    let result = crate::observability::spawn_blocking(move || {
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
async fn operator<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    request: std::result::Result<
        Json<agent360_application::operator::Request>,
        axum::extract::rejection::JsonRejection,
    >,
) -> Response {
    use agent360_application::operator::Failure;
    let Ok(caller) = state.identity.verify(&headers) else {
        return (StatusCode::UNAUTHORIZED, Json(Failure::Denied)).into_response();
    };
    let Ok(Json(request)) = request else {
        return (StatusCode::BAD_REQUEST, Json(Failure::Invalid)).into_response();
    };
    match crate::observability::spawn_blocking(move || state.app.command(&caller, request))
        .await
        .unwrap_or(Err(Failure::Unavailable))
    {
        Ok(reply) => Json(reply).into_response(),
        Err(error) => (
            match error {
                Failure::Denied => StatusCode::FORBIDDEN,
                Failure::Conflict => StatusCode::CONFLICT,
                Failure::Invalid => StatusCode::BAD_REQUEST,
                Failure::Version => StatusCode::NOT_ACCEPTABLE,
                Failure::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            },
            Json(error),
        )
            .into_response(),
    }
}
async fn output_page<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(run): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<agent360_application::OutputPage>, ApiError> {
    let caller = state.identity.verify(&headers).map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            Error("authentication required".into()),
        )
    })?;
    let cursor = headers
        .get("x-agent360-output-cursor")
        .map(|v| {
            serde_json::from_slice(v.as_bytes()).map_err(|_| {
                ApiError(
                    StatusCode::BAD_REQUEST,
                    Error("invalid output cursor".into()),
                )
            })
        })
        .transpose()?;
    let follow = headers
        .get("x-agent360-follow")
        .is_some_and(|v| v == "until-idle");
    for attempt in 0..=50 {
        let app = state.app.clone();
        let (run, caller, cursor) = (run.clone(), caller.clone(), cursor.clone());
        let page =
            crate::observability::spawn_blocking(move || app.observe_output(&run, &caller, cursor))
                .await
                .ok()
                .and_then(Result::ok)
                .ok_or_else(|| {
                    ApiError(StatusCode::NOT_FOUND, Error("output unavailable".into()))
                })?;
        if !follow || page.idle() || page.gap || !page.frames.is_empty() || attempt == 50 {
            return Ok(Json(page));
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    unreachable!()
}
async fn observation<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(run): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<agent360_application::Observation>, ApiError> {
    let caller = state.identity.verify(&headers).map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            Error("authentication required".into()),
        )
    })?;
    let cursor = headers
        .get("x-agent360-cursor")
        .map(|v| {
            serde_json::from_slice(v.as_bytes()).map_err(|_| {
                ApiError(
                    StatusCode::BAD_REQUEST,
                    Error("invalid event cursor".into()),
                )
            })
        })
        .transpose()?;
    crate::observability::spawn_blocking(move || state.app.observe_run(&run, &caller, cursor))
        .await
        .ok()
        .and_then(Result::ok)
        .map(Json)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, Error("run unavailable".into())))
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
    app.authorize(&caller, Operation::SubscribeRun(run.clone()))?;
    let run = crate::observability::spawn_blocking(move || app.graph_run(&run))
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
        state.app,
        caller,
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

async fn tool_questions<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<Vec<agent360_application::ToolQuestion>>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    crate::observability::spawn_blocking(move || state.app.tool_questions(&id, &caller))
        .await
        .ok()
        .and_then(Result::ok)
        .map(Json)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, Error("question unavailable".into())))
}
async fn answer_tool<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(answer): Json<agent360_application::ToolAnswer>,
) -> std::result::Result<Json<Value>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let run =
        crate::observability::spawn_blocking(move || state.app.answer_tool(&id, &caller, answer))
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or_else(|| ApiError(StatusCode::CONFLICT, Error("decision unavailable".into())))?;
    Ok(Json(json!({"run_id":run.id,"status":run.status})))
}

async fn cancel<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<Value>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let run = crate::observability::spawn_blocking(move || state.app.cancel_run(&id, &caller))
        .await
        .map_err(|_| Error("cancellation worker failed".into()))??;
    Ok(Json(json!({"requested":true,"run":run})))
}
#[derive(serde::Deserialize)]
struct ChildPage {
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_child_limit")]
    limit: usize,
}
fn default_child_limit() -> usize {
    128
}
async fn children<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(id): Path<String>,
    axum::extract::Query(page): axum::extract::Query<ChildPage>,
    headers: HeaderMap,
) -> std::result::Result<Json<agent360_core::FanOutReport>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let report = crate::observability::spawn_blocking(move || {
        state.app.child_runs(&id, &caller, page.offset, page.limit)
    })
    .await
    .map_err(|_| Error("child inspection worker failed".into()))??;
    Ok(Json(report))
}
async fn retry_child<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path((parent, child)): Path<(String, String)>,
    headers: HeaderMap,
) -> std::result::Result<Json<agent360_application::GraphRun>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let run = crate::observability::spawn_blocking(move || {
        state.app.retry_child(&parent, &child, &caller)
    })
    .await
    .map_err(|_| Error("child retry worker failed".into()))??;
    Ok(Json(run))
}
async fn inspect<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Json<serde_json::Value>, ApiError> {
    let caller = state
        .identity
        .verify(&headers)
        .map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let run =
        crate::observability::spawn_blocking(move || state.app.inspect_document(&id, &caller))
            .await
            .map_err(|_| Error("inspection worker failed".into()))??;
    Ok(Json(run))
}

fn slack_timestamp(value: &str) -> Option<u128> {
    let (seconds, fraction) = value.split_once('.')?;
    if fraction.len() > 6 || fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(
        seconds.parse::<u128>().ok()?.checked_mul(1_000_000)?
            + fraction.parse::<u128>().ok()? * 10u128.pow(6 - fraction.len() as u32),
    )
}
#[derive(Deserialize)]
struct SlackEnvelope {
    team_id: String,
    event_id: String,
    event: SlackBody,
}
#[derive(Deserialize)]
struct SlackBody {
    event_ts: Option<String>,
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
    let trace = request_trace(&headers, settings.verifier.trace_context(&headers));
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
    app: Arc<Application<'static, S>>,
    trigger: String,
    (surface, agent): (String, String),
    value: Value,
    trace: Option<telemetry::TraceContext>,
    delivery: Arc<dyn crate::slack::SlackDelivery>,
) -> Result<Value> {
    let mut operation = trace
        .as_ref()
        .map(|parent| telemetry::Operation::continue_from(telemetry::SLACK_ACCEPT, parent))
        .unwrap_or_else(|| telemetry::Operation::start(telemetry::SLACK_ACCEPT));
    let trace = Some(operation.context());
    let result = operation
        .in_context(async {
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
            let envelope: SlackEnvelope = serde_json::from_value(value)
                .map_err(|_| Error("invalid Slack event payload".into()))?;
            if !delivery.accepts(&surface, &envelope.team_id) {
                return Err(Error("Slack installation is not configured".into()));
            }
            if envelope.event.kind == "agent_session_stopped" {
                return crate::observability::spawn_blocking(move || {
                    let user = envelope
                        .event
                        .user
                        .ok_or_else(|| Error("Slack Stop user missing".into()))?;
                    let caller = app.resolve_surface_user(&surface, &envelope.team_id, &user)?;
                    let channel = envelope
                        .event
                        .channel
                        .ok_or_else(|| Error("Slack Stop channel missing".into()))?;
                    let thread = envelope
                        .event
                        .thread_ts
                        .ok_or_else(|| Error("Slack Stop thread missing".into()))?;
                    let at = envelope
                        .event
                        .event_ts
                        .ok_or_else(|| Error("Slack Stop timestamp missing".into()))?;
                    let cutoff = slack_timestamp(&at)
                        .ok_or_else(|| Error("invalid Slack Stop timestamp".into()))?;
                    let matching = delivery
                        .pending_work()?
                        .into_iter()
                        .filter(|work| {
                            work.surface == surface
                                && work.message.team == envelope.team_id
                                && work.message.agent == agent
                                && work.message.channel == channel
                                && work.message.thread == thread
                                && work.message.external_user == user
                                && work.message.message_ts.as_deref().is_none_or(|ts| {
                                    slack_timestamp(ts).is_some_and(|ts| ts <= cutoff)
                                })
                        })
                        .collect();
                    let targets = delivery.stop_targets(&envelope.event_id, matching)?;
                    for work in targets {
                        if work.surface != surface
                            || work.message.team != envelope.team_id
                            || work.message.external_user != user
                            || work.message.channel != channel
                            || work.message.thread != thread
                            || work.message.agent != agent
                        {
                            return Err(Error(
                                "Slack Stop event changed its authorized route".into(),
                            ));
                        }
                        app.cancel_run(&work.run_id, &caller)?;
                        let cleanup = delivery.clone();
                        crate::observability::spawn_blocking(move || {
                            if cleanup.clear_progress(&work.message).is_err() {
                                tracing::warn!("Slack Stop cleanup pending");
                            }
                        });
                    }
                    Ok(json!({"ok":true}))
                })
                .await
                .map_err(|_| Error("Slack Stop worker failed".into()))?;
            }
            if envelope.event.kind != "message"
                || envelope.event.bot_id.is_some()
                || envelope.event.subtype.is_some()
            {
                return Ok(json!({"ok":true,"ignored":true}));
            }
            crate::observability::spawn_blocking(move || {
                use crate::slack::SlackAdmission;
                let user = envelope
                    .event
                    .user
                    .ok_or_else(|| Error("Slack user missing".into()))?;
                let thread = envelope
                    .event
                    .thread_ts
                    .or(envelope.event.ts.clone())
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
                    message_ts: envelope.event.ts.clone(),
                    event_id: envelope.event_id.clone(),
                    team: envelope.team_id,
                    external_user: user,
                    channel,
                    thread,
                    agent,
                    content: incoming.payload.clone(),
                };
                // The transport and installation were verified above. A matching DM
                // can reach this point even when the sender has no application link.
                delivery.observe_admission(&message, SlackAdmission::VerifyingMember);
                let caller = app
                    .resolve_surface_user(&surface, &message.team, &message.external_user)
                    .inspect_err(|error| {
                        let stage = match telemetry::Reason::from_error(error) {
                            telemetry::Reason::IdentityNotLinked => SlackAdmission::Unlinked,
                            _ => SlackAdmission::IdentityUnavailable,
                        };
                        delivery.observe_admission(&message, stage);
                    })?;
                let trace_header = trace.as_ref().map(telemetry::TraceContext::header);
                let accepted = delivery
                    .claim_event(&message)
                    .and_then(|()| app.enqueue_event(incoming, &caller, trace_header.as_deref()))
                    .inspect_err(|_| {
                        delivery.observe_admission(&message, SlackAdmission::Rejected)
                    })?;
                let work = crate::slack::SlackWork {
                    run_id: accepted.run.id.clone(),
                    surface,
                    trigger,
                    message,
                };
                let queue = app
                    .run_trace_context(&work.run_id)
                    .map(|parent| {
                        telemetry::Operation::continue_from(telemetry::SLACK_QUEUE, &parent)
                    })
                    .unwrap_or_else(|| telemetry::Operation::start(telemetry::SLACK_QUEUE));
                let mut queue = queue;
                let durable = {
                    let _scope = queue.enter_context();
                    delivery.record_work(work.clone()).inspect_err(|_| {
                        delivery.observe_admission(&work.message, SlackAdmission::QueueUnavailable);
                    })?
                };
                delivery.observe_admission(&work.message, SlackAdmission::Accepted);
                queue.outcome(if durable {
                    telemetry::QUEUED
                } else {
                    telemetry::SUCCESS
                });
                if !durable {
                    let adapter = crate::incoming::api::slack::SlackAdapter {
                        surface: work.surface,
                        trigger: work.trigger,
                    };
                    crate::observability::spawn_blocking(move || {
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
        })
        .await;
    if result.is_ok() {
        operation.success();
    }
    result
}

fn drain_slack<S: RunStore>(
    app: &Application<'_, S>,
    delivery: &dyn crate::slack::SlackDelivery,
) -> Result<()> {
    let mut count = 0;
    for work in delivery.pending_work()? {
        let mut worker = app
            .run_trace_context(&work.run_id)
            .map(|parent| telemetry::Operation::continue_from(telemetry::SLACK_WORK, &parent))
            .unwrap_or_else(|| telemetry::Operation::start(telemetry::SLACK_WORK));
        let _scope = worker.enter_context();
        let run = app.graph_run(&work.run_id)?;
        if run.status == agent360_core::RunStatus::WaitingForApproval {
            if delivery
                .finish_progress_with_reason(&work.message, run.status, run.stop_reason)
                .is_err()
            {
                tracing::warn!("Slack progress cleanup failed");
            }
            request_slack_approvals(app, delivery, &work.message, &run, 0)?;
            worker.outcome(telemetry::PAUSED);
            continue;
        }
        if matches!(
            run.status,
            agent360_core::RunStatus::Failed | agent360_core::RunStatus::Cancelled
        ) {
            if delivery
                .finish_progress_with_reason(&work.message, run.status, run.stop_reason)
                .is_err()
            {
                tracing::warn!("Slack progress cleanup pending");
                continue;
            }
            delivery.finish_work(&work.run_id)?;
            if run.status == agent360_core::RunStatus::Cancelled {
                worker.outcome(telemetry::CANCELLED);
            }
            count += 1;
        } else {
            let caller = app.resolve_surface_user(
                &work.surface,
                &work.message.team,
                &work.message.external_user,
            )?;
            let adapter = crate::incoming::api::slack::SlackAdapter {
                surface: work.surface,
                trigger: work.trigger,
            };
            if let Ok(done) = adapter.handle(app, work.message, &caller, None, delivery)
                && done.run.status == agent360_core::RunStatus::Succeeded
            {
                delivery.finish_work(&work.run_id)?;
                worker.success();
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
    app: &Application<'_, S>,
    delivery: &dyn crate::slack::SlackDelivery,
    message: &crate::slack::SlackMessage,
    run: &agent360_application::GraphRun,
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
/// Start the incoming HTTP listener from a configured application.
pub async fn serve_app<S: RunStore + 'static>(
    app: Arc<Application<'static, S>>,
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
    pub(crate) server: Option<server::ServerSettings>,
    #[cfg(unix)]
    pub(crate) private_studio: Option<(std::path::PathBuf, Arc<dyn IdentityVerifier>)>,
    #[cfg(unix)]
    pub(crate) surface_slots: crate::incoming::api::surface_store::Slots,
    pub listen: std::net::SocketAddr,
    pub identity: Arc<dyn IdentityVerifier>,
    pub http: HttpSettings,
    slack_connections: Option<(SlackConnections, Arc<dyn agent360_core::StateStore>)>,
    /// Admit cron occurrences; accepted workflows recover even when this is false.
    pub scheduling: bool,
}
impl ApiConfig {
    pub fn new(listen: std::net::SocketAddr, identity: Arc<dyn IdentityVerifier>) -> Self {
        Self {
            listen,
            identity,
            #[cfg(unix)]
            private_studio: None,
            #[cfg(unix)]
            surface_slots: Default::default(),
            server: None,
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
            verifier: Arc::new(crate::incoming::api::slack_auth::SlackSigningVerifier::new(
                secret,
            )?),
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
impl<S: RunStore + 'static> agent360_application::ApiAdapter<Application<'static, S>>
    for ApiConfig
{
    async fn start(mut self, application: Application<'static, S>) -> Result<()> {
        let mut app = application;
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
            crate::observability::spawn_blocking(move || connections.resolve(store, &application))
                .await
                .map_err(|_| Error("Slack connection configuration worker failed".into()))??
        } else {
            ResolvedSlackConnections::default()
        };
        for (agent, surface, installation, sink) in std::mem::take(&mut resolved.notifications) {
            app.bind_notification_transport(&agent, &surface, &installation, sink)?;
        }
        let app = Arc::new(app);
        let maintenance_app = app.clone();
        let socket_app = app.clone();
        let socket_trigger = self.http.user_message_trigger.clone();
        let sockets = std::mem::take(&mut resolved.sockets);
        tracing::info!(
            socket_clients = sockets.len(),
            http_connections = resolved
                .entries
                .values()
                .filter(|entry| entry.ingress.is_some())
                .count(),
            "Slack transport configuration resolved"
        );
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
        #[cfg(unix)]
        let private = if let Some((path, identity)) = self.private_studio {
            use std::os::unix::fs::{FileTypeExt, PermissionsExt};
            // Only remove a stale socket, never an ordinary file or symlink.
            if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_socket())
                && tokio::net::UnixStream::connect(&path)
                    .await
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused)
            {
                std::fs::remove_file(&path)
                    .map_err(|_| Error("cannot clear stale Studio socket".into()))?;
            }
            let listener = tokio::net::UnixListener::bind(&path)
                .map_err(|_| Error("cannot bind private Studio socket".into()))?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
                .map_err(|_| Error("cannot protect Studio socket".into()))?;
            let routes: Router = admin::routes::<S>()
                .layer(axum::Extension(Arc::new(self.surface_slots)))
                .layer(axum::middleware::from_fn(observe_request))
                .layer(DefaultBodyLimit::max(constants::MAX_HTTP_BODY))
                .with_state(HttpState {
                    playground: Arc::default(),
                    app: app.clone(),
                    identity,
                    settings: self.http.clone(),
                    slack_connections: Arc::new(ResolvedSlackConnections {
                        entries: resolved.entries.clone(),
                        ..Default::default()
                    }),
                });
            Some((listener, routes))
        } else {
            None
        };
        let router = standard_routes(
            app.clone(),
            self.identity,
            self.http,
            resolved,
            true,
            self.server,
        )?
        .layer(axum::middleware::from_fn(observe_request))
        .layer(DefaultBodyLimit::max(constants::MAX_HTTP_BODY));
        let startup_delivery = slack_delivery.clone();
        crate::observability::spawn_blocking(move || {
            for delivery in startup_delivery {
                delivery.validate_connection()?;
            }
            app.resume_pending()
        })
        .await
        .map_err(|_| Error("API startup worker failed".into()))??;
        let (stop, mut stop_rx) = tokio::sync::watch::channel(false);
        #[cfg(unix)]
        let mut private_stop = stop_rx.clone();
        let mut http_stop = stop_rx.clone();
        let serving = async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    let _ = http_stop.changed().await;
                })
                .await
                .map_err(|_| Error("API listener failed".into()))
        };
        #[cfg(unix)]
        let serving = async move {
            let Some((listener, routes)) = private else {
                return serving.await;
            };
            let studio = async move {
                axum::serve(listener, routes)
                    .with_graceful_shutdown(async move {
                        let _ = private_stop.changed().await;
                    })
                    .await
                    .map_err(|_| Error("private Studio listener failed".into()))
            };
            tokio::try_join!(serving, studio).map(|_| ())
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
                    crate::observability::spawn_blocking(move || {
                        drain_slack(&app, delivery.as_ref())
                    })
                    .await
                    .map_err(|_| Error("Slack delivery worker failed".into()))??;
                }
                if self.scheduling {
                    let app = maintenance_app.clone();
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| Error(e.to_string()))?
                        .as_secs() as i64;
                    crate::observability::spawn_blocking(move || app.tick(now))
                        .await
                        .map_err(|_| Error("scheduler worker failed".into()))??;
                }
                let app = maintenance_app.clone();
                crate::observability::spawn_blocking(move || app.resume_pending())
                    .await
                    .map_err(|_| Error("workflow recovery worker failed".into()))??;
            }
            #[allow(unreachable_code)]
            Ok::<(), Error>(())
        };
        tracing::info!("API listener ready; transport tasks starting");
        tokio::pin!(serving, socket);
        tokio::select! {
            result = &mut serving => result,
            result = &mut socket => result,
            result = maintenance => result,
            signal = shutdown_signal() => {
                signal.map_err(|_| Error("API shutdown signal failed".into()))?;
                tracing::info!("API shutdown requested; stopping transports");
                let _ = stop.send(true);
                let shutdown = tokio::time::timeout(std::time::Duration::from_secs(constants::API_SHUTDOWN_SECONDS), async {
                    tokio::join!(&mut serving, &mut socket)
                }).await;
                if shutdown.is_err() {
                    tracing::warn!("API shutdown grace period expired");
                } else {
                    tracing::info!("API shutdown wait completed");
                }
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
    app: Arc<Application<'static, S>>,
    surface: String,
    payload: Value,
    delivery: Arc<dyn crate::slack::SlackDelivery>,
) -> Result<()> {
    agent360_core::telemetry::observe_async(agent360_core::telemetry::SLACK_ACCEPT, async {
        if payload["type"] != "block_actions" {
            return Ok(());
        }
        crate::observability::spawn_blocking(move || {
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
            if action["action_id"] == "agent360_connect" {
                let reject = || Error("private connection action denied".into());
                let channel = payload["channel"]["id"]
                    .as_str()
                    .filter(|v| v.starts_with('D'))
                    .ok_or_else(reject)?;
                let thread = payload["message"]["thread_ts"]
                    .as_str()
                    .or_else(|| payload["message"]["ts"].as_str())
                    .ok_or_else(reject)?;
                let state = action["value"].as_str().ok_or_else(reject)?;
                // Opaque Connect challenge only. OAuth responses never travel via Slack.
                app.connect_callback(
                    &caller,
                    &surface,
                    &json!([team, channel, thread]).to_string(),
                    state,
                    "signed_slack_action",
                )
                .map_err(|_| reject())?;
                return Ok(());
            }
            if action["action_id"] == "agent360_view" {
                let channel = payload["channel"]["id"]
                    .as_str()
                    .ok_or_else(|| Error("missing channel".into()))?;
                let thread = payload["message"]["thread_ts"]
                    .as_str()
                    .or_else(|| payload["message"]["ts"].as_str())
                    .ok_or_else(|| Error("missing thread".into()))?;
                return app.message_action(
                    &caller,
                    &surface,
                    &json!([team, channel, thread]).to_string(),
                    action["value"].as_str().unwrap_or_default(),
                );
            }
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
                            && approval.decided_by.as_deref() == Some(&user.user_id)
                    });
                return if duplicate { Ok(()) } else { Err(error) };
            }
            crate::observability::spawn_blocking(move || {
                app.resume_decision(&target.run_id, &target.step, &caller)
            });
            Ok(())
        })
        .await
        .map_err(|_| Error("approval worker failed".into()))?
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn metrics_require_identity_and_do_not_expose_request_secrets() {
        struct TestIdentity;
        impl IdentityVerifier for TestIdentity {
            fn verify(&self, headers: &HeaderMap) -> Result<VerifiedCaller> {
                if headers
                    .get("authorization")
                    .is_some_and(|h| h == "Bearer private-test-token")
                {
                    VerifiedCaller::new("test-operator")
                } else {
                    Err(Error("unauthorized".into()))
                }
            }
        }
        let app = Arc::new(Application::new(agent360_storage::MemoryRunStore::default()));
        let routes = router(app, Arc::new(TestIdentity), HttpSettings::default()).unwrap();
        let denied = routes
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/v1/metrics")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        let response = routes
            .oneshot(
                axum::http::Request::builder()
                    .uri("/v1/metrics?secret=private-query")
                    .header("authorization", "Bearer private-test-token")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/plain; version=0.0.4")
        );
        let body = axum::body::to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap();
        let text = std::str::from_utf8(&body).unwrap();
        assert!(text.contains("agent360_operations_total"));
        for secret in ["private-query", "private-test-token", "test-operator"] {
            assert!(!text.contains(secret));
        }
    }

    #[tokio::test]
    async fn internal_http_trace_context_cannot_be_spoofed_by_a_request_header() {
        let forged = telemetry::TraceContext::fresh();
        let routes = Router::new()
            .route(
                "/probe",
                axum::routing::get(|headers: HeaderMap| async move {
                    request_trace(&headers, None).unwrap().header()
                }),
            )
            .layer(axum::middleware::from_fn(observe_request));
        let response = routes
            .oneshot(
                axum::http::Request::builder()
                    .uri("/probe")
                    .header(INTERNAL_TRACE, forged.header())
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let actual = telemetry::TraceContext::parse(std::str::from_utf8(&body).unwrap()).unwrap();
        assert_ne!(actual.trace_id, forged.trace_id);
    }
    use crate::incoming::api::slack_connection::ResolvedSlackConnection;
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
            probe: None,
            surface: surface.into(),
            manifest: None,
            ingress: Some(ingress),
        };
        let state = HttpState {
            playground: Arc::default(),
            app: Arc::new(Application::new(MemoryRunStore::default())),
            identity: Arc::new(LocalIdentity),
            settings: HttpSettings::default(),
            slack_connections: Arc::new(ResolvedSlackConnections {
                entries: BTreeMap::from([
                    ("sales".into(), connection("sales-slack", sales.clone())),
                    ("hr".into(), connection("hr-slack", hr.clone())),
                ]),
                sockets: vec![],
                notifications: vec![],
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

pub mod workflows;
