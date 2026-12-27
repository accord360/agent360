//! Validated public HTTP surface. A supplied transport receives only a fully built router.
use super::{
    HttpSettings, INTERNAL_TRACE, IdentityVerifier, ResolvedSlackConnections, standard_routes,
};
use agent360_application::{Application, VerifiedCaller};
use agent360_core::{Error, Result, RunStore, telemetry};
pub use axum::Router;
use axum::{
    Json,
    body::{Body, Bytes, HttpBody},
    extract::{Extension, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::post,
};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::{Instant, Sleep};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Success,
    Rejected,
    Failure,
    Timeout,
    Disconnected,
}

/// Hooks may add only validated public presentation hints.
#[derive(Default, Clone)]
pub struct Extensions {
    locale: Option<String>,
}
impl Extensions {
    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }
    pub fn set_locale(&mut self, value: &str) -> Result<()> {
        if value.len() > 16
            || !value
                .split('-')
                .all(|s| (2..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            return Err(Error("invalid locale".into()));
        }
        self.locale = Some(value.into());
        Ok(())
    }
}
#[derive(Clone)]
pub struct RequestContext {
    caller: VerifiedCaller,
    application: Arc<str>,
    route: Arc<str>,
    extensions: Extensions,
}
impl RequestContext {
    pub fn caller(&self) -> &VerifiedCaller {
        &self.caller
    }
    pub fn application(&self) -> &str {
        &self.application
    }
    pub fn route(&self) -> &str {
        &self.route
    }
    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }
}
pub trait Middleware: Send + Sync + 'static {
    fn before(&self, request: &RequestContext, hints: &mut Extensions) -> Result<()>;
    fn after(&self, outcome: Outcome);
}
type Handler = dyn Fn(RequestContext, Value) -> Result<Value> + Send + Sync;
#[derive(Clone)]
pub struct Route {
    path: String,
    permission: String,
    handler: Option<Arc<Handler>>,
}
fn invalid() -> Error {
    Error("invalid server configuration or route contract".into())
}
impl Route {
    pub fn post<I: DeserializeOwned + JsonSchema, O: Serialize + JsonSchema>(
        path: &str,
        handler: impl Fn(RequestContext, I) -> Result<O> + Send + Sync + 'static,
    ) -> Self {
        let input = jsonschema::validator_for(&serde_json::json!(schemars::schema_for!(I)));
        let output = jsonschema::validator_for(&serde_json::json!(schemars::schema_for!(O)));
        let handler: Option<Arc<Handler>> = match (input, output) {
            (Ok(input), Ok(output)) => Some(Arc::new(move |ctx, body| {
                if !input.is_valid(&body) {
                    return Err(Error("input".into()));
                }
                let value = serde_json::from_value(body).map_err(|_| Error("input".into()))?;
                let answer = handler(ctx, value).map_err(|_| invalid())?;
                let result = serde_json::to_value(answer).map_err(|_| invalid())?;
                if !output.is_valid(&result) {
                    return Err(invalid());
                }
                Ok(result)
            })),
            _ => None,
        };
        Self {
            path: path.into(),
            permission: String::new(),
            handler,
        }
    }
    pub fn require(mut self, permission: &str) -> Self {
        self.permission = permission.into();
        self
    }
}
fn normalize(path: &str) -> Result<String> {
    if !path.starts_with('/')
        || path.len() > 256
        || path.contains("//")
        || !path.split('/').all(|p| {
            p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
    {
        return Err(invalid());
    }
    Ok(path.trim_end_matches('/').to_string())
}
fn reserved(path: &str) -> bool {
    matches!(
        path.split('/').nth(1),
        Some("" | "health" | "v1" | "admin" | "studio" | "metrics" | "operator")
    )
}
#[derive(Clone, Copy)]
pub struct Capabilities {
    pub streaming: bool,
    pub cancellation: bool,
    pub signed_bytes: bool,
    pub completion: bool,
    pub body_limit: bool,
    pub private_admin_isolation: bool,
}
impl Capabilities {
    pub const STANDARD: Self = Self {
        streaming: true,
        cancellation: true,
        signed_bytes: true,
        completion: true,
        body_limit: true,
        private_admin_isolation: true,
    };
    pub fn validate(self) -> Result<()> {
        if !(self.streaming
            && self.cancellation
            && self.signed_bytes
            && self.completion
            && self.body_limit
            && self.private_admin_isolation)
        {
            return Err(Error(
                "host cannot enforce required HTTP capabilities".into(),
            ));
        }
        Ok(())
    }
}
pub trait HostAdapter: Send + Sized {
    fn capabilities(&self) -> Capabilities;
    fn serve(self, listen: SocketAddr, router: Router) -> impl Future<Output = Result<()>> + Send;
}
pub struct DefaultHost;
impl HostAdapter for DefaultHost {
    fn capabilities(&self) -> Capabilities {
        Capabilities::STANDARD
    }
    async fn serve(self, listen: SocketAddr, router: Router) -> Result<()> {
        let listener = tokio::net::TcpListener::bind(listen)
            .await
            .map_err(|_| Error("listener unavailable".into()))?;
        super::serve(listener, router)
            .await
            .map_err(|_| Error("HTTP host stopped".into()))
    }
}
#[derive(Clone)]
pub struct ServerSettings {
    prefix: String,
    listen: SocketAddr,
    remote: bool,
    origins: BTreeSet<String>,
    max: usize,
    timeout: Duration,
    identity: Option<Arc<dyn IdentityVerifier>>,
    routes: Vec<Route>,
    hooks: Vec<Arc<dyn Middleware>>,
}
impl ServerSettings {
    pub fn local() -> Self {
        Self {
            prefix: "/".into(),
            listen: ([127, 0, 0, 1], 3600).into(),
            remote: false,
            origins: Default::default(),
            max: super::constants::MAX_HTTP_BODY,
            timeout: Duration::from_secs(120),
            identity: None,
            routes: vec![],
            hooks: vec![],
        }
    }
    pub(crate) fn address(&self) -> SocketAddr {
        self.listen
    }
    pub(crate) fn for_application(
        mut self,
        listen: SocketAddr,
        identity: Arc<dyn IdentityVerifier>,
    ) -> Result<Self> {
        if self.identity.is_some() {
            return Err(Error(
                "set application authentication once with with_identity".into(),
            ));
        }
        self.listen = listen;
        self.identity = Some(identity);
        self.validate(Capabilities::STANDARD)?;
        Ok(self)
    }
    pub fn listen(mut self, addr: SocketAddr) -> Self {
        self.listen = addr;
        self
    }
    pub fn allow_remote(mut self) -> Self {
        self.remote = true;
        self
    }
    pub fn allow_origin(mut self, origin: &str) -> Self {
        self.origins.insert(origin.to_owned());
        self
    }
    pub fn prefix(mut self, path: &str) -> Self {
        self.prefix = path.into();
        self
    }
    pub fn timeout(mut self, limit: Duration) -> Self {
        self.timeout = limit;
        self
    }
    pub fn max_body_bytes(mut self, n: usize) -> Self {
        self.max = n;
        self
    }
    pub fn authenticate(mut self, identity: impl IdentityVerifier + 'static) -> Self {
        self.identity = Some(Arc::new(identity));
        self
    }
    pub fn route(mut self, route: Route) -> Self {
        self.routes.push(route);
        self
    }
    pub fn middleware(mut self, hook: impl Middleware) -> Self {
        self.hooks.push(Arc::new(hook));
        self
    }
    pub fn validate(&self, caps: Capabilities) -> Result<()> {
        caps.validate()?;
        let prefix = normalize(&self.prefix)?;
        if !prefix.is_empty() && reserved(&prefix)
            || !(1..=super::constants::MAX_HTTP_BODY).contains(&self.max)
            || !(Duration::from_millis(1)..=Duration::from_secs(3600)).contains(&self.timeout)
            || self.identity.is_none()
            || (!self.listen.ip().is_loopback() && (!self.remote || self.origins.is_empty()))
            || self.routes.len() > 128
            || self.origins.len() > 32
            || self.hooks.len() > 32
        {
            return Err(invalid());
        }
        for origin in &self.origins {
            let url = reqwest::Url::parse(origin).map_err(|_| invalid())?;
            if url.origin().ascii_serialization() != *origin
                || origin.len() > 256
                || url.scheme() != "https"
                    && !(self.listen.ip().is_loopback()
                        && url.scheme() == "http"
                        && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
            {
                return Err(invalid());
            }
        }
        let mut seen = BTreeSet::new();
        for route in &self.routes {
            let path = normalize(&route.path)?;
            if reserved(&path)
                || !seen.insert(path)
                || route.permission.is_empty()
                || route.permission.len() > 100
                || !route
                    .permission
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
                || route.handler.is_none()
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
    pub async fn serve_with<S: RunStore + 'static>(
        self,
        app: Arc<Application<'static, S>>,
        host: impl HostAdapter,
    ) -> Result<()> {
        let listen = self.listen;
        let router = self.mount(app, host.capabilities())?;
        host.serve(listen, router).await
    }
    pub fn mount<S: RunStore + 'static>(
        self,
        app: Arc<Application<'static, S>>,
        caps: Capabilities,
    ) -> Result<Router> {
        self.validate(caps)?;
        let application = Arc::from(app.application_key());
        let routes = standard_routes(
            app,
            Arc::new(Checked),
            HttpSettings::default(),
            ResolvedSlackConnections::default(),
            false,
            None,
        )?;
        self.wrap(routes, application)
    }
    pub(super) fn wrap(self, mut routes: Router, application: Arc<str>) -> Result<Router> {
        let prefix = normalize(&self.prefix)?;
        let identity = self.identity.ok_or_else(invalid)?;
        let mut permissions = BTreeMap::new();
        for route in self.routes {
            let path = normalize(&route.path)?;
            permissions.insert(path.clone(), route.permission);
            let handler = route.handler.ok_or_else(invalid)?;
            routes = routes.route(
                &path,
                post(
                    move |Extension(ctx): Extension<RequestContext>, body: Bytes| async move {
                        let Ok(body) = serde_json::from_slice(&body) else {
                            return StatusCode::BAD_REQUEST.into_response();
                        };
                        match crate::observability::spawn_blocking(move || handler(ctx, body)).await
                        {
                            Ok(Ok(reply)) => Json(reply).into_response(),
                            Ok(Err(e)) if e.0 == "input" => {
                                StatusCode::UNPROCESSABLE_ENTITY.into_response()
                            }
                            _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                        }
                    },
                ),
            );
        }
        let gate = Arc::new(Gate {
            identity,
            application,
            permissions,
            hooks: self.hooks,
            origins: self.origins,
            timeout: self.timeout,
            max: self.max,
        });
        let routes = routes.layer(from_fn_with_state(gate, guard));
        Ok(if prefix.is_empty() {
            routes
        } else {
            Router::new().nest(&prefix, routes)
        })
    }
}

struct Gate {
    identity: Arc<dyn IdentityVerifier>,
    application: Arc<str>,
    permissions: BTreeMap<String, String>,
    hooks: Vec<Arc<dyn Middleware>>,
    origins: BTreeSet<String>,
    timeout: Duration,
    max: usize,
}

// Never forward credentials or a caller-controlled identity assertion to the
// built-in handler. Verification occurs exactly once in the outer boundary.
tokio::task_local! {static REQUEST:RequestContext;}
pub(super) struct Checked;
impl IdentityVerifier for Checked {
    fn verify(&self, _: &HeaderMap) -> Result<VerifiedCaller> {
        REQUEST
            .try_with(|ctx| ctx.caller.clone())
            .map_err(|_| Error("unverified request".into()))
    }
}

struct Completion {
    entered: Vec<Arc<dyn Middleware>>,
    operation: telemetry::Operation,
    outcome: Outcome,
}
impl Drop for Completion {
    fn drop(&mut self) {
        use telemetry::Reason;
        match self.outcome {
            Outcome::Success => self.operation.success(),
            Outcome::Rejected => {
                self.operation.reason(Reason::HttpClient);
                self.operation.outcome(telemetry::REJECTED);
            }
            Outcome::Failure => self.operation.reason(Reason::HttpServer),
            Outcome::Timeout => self.operation.reason(Reason::DeadlineExceeded),
            Outcome::Disconnected => self.operation.reason(Reason::Cancelled),
        }
        while let Some(h) = self.entered.pop() {
            let _ =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.after(self.outcome)));
        }
    }
}
struct Finishing {
    body: Body,
    completion: Option<Completion>,
    deadline: Pin<Box<Sleep>>,
    outcome: Outcome,
}
impl Finishing {
    fn finish(&mut self, outcome: Outcome) {
        if let Some(mut done) = self.completion.take() {
            done.outcome = outcome;
        }
    }
}
impl HttpBody for Finishing {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<http_body::Frame<Bytes>, axum::Error>>> {
        if self.completion.is_none() {
            return Poll::Ready(None);
        }
        if self.deadline.as_mut().poll(cx).is_ready() {
            self.finish(Outcome::Timeout);
            return Poll::Ready(Some(Err(axum::Error::new(std::io::Error::from(
                std::io::ErrorKind::TimedOut,
            )))));
        }
        let frame = Pin::new(&mut self.body).poll_frame(cx);
        if let Poll::Ready(ref f) = frame {
            let outcome = self.outcome;
            if matches!(f, Some(Err(_))) {
                self.finish(Outcome::Failure);
            } else if f.is_none() || self.body.is_end_stream() {
                self.finish(outcome);
            }
        }
        frame
    }
}

async fn guard(State(gate): State<Arc<Gate>>, mut request: Request, next: Next) -> Response {
    let mut done = Completion {
        operation: telemetry::Operation::start(telemetry::HTTP),
        entered: vec![],
        outcome: Outcome::Rejected,
    };
    let deadline = Instant::now() + gate.timeout;
    let path = request.uri().path().to_owned();
    if request.headers().get_all("origin").iter().count() > 1
        || request
            .headers()
            .get("origin")
            .is_some_and(|o| !o.to_str().is_ok_and(|s| gate.origins.contains(s)))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    for name in [
        INTERNAL_TRACE,
        "x-agent360-user",
        "x-agent360-project",
        "x-agent360-role",
        "x-agent360-caller",
        "x-agent360-subject",
        "x-agent360-grants",
        "traceparent",
        "tracestate",
        "baggage",
    ] {
        request.headers_mut().remove(name);
    }
    if path != "/health" {
        let Ok(caller) = gate.identity.verify(request.headers()) else {
            return StatusCode::UNAUTHORIZED.into_response();
        };
        if let Some(grant) = gate.permissions.get(&path)
            && !gate
                .identity
                .allows_route(&caller, &gate.application, grant)
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        let route = request
            .extensions()
            .get::<axum::extract::MatchedPath>()
            .map(|r| r.as_str())
            .unwrap_or("unmatched");
        let mut ctx = RequestContext {
            caller,
            application: gate.application.clone(),
            route: Arc::from(route),
            extensions: Extensions::default(),
        };
        for hook in &gate.hooks {
            done.entered.push(hook.clone());
            let mut hints = ctx.extensions.clone();
            if hook.before(&ctx, &mut hints).is_err() {
                return StatusCode::FORBIDDEN.into_response();
            }
            ctx.extensions = hints;
        }
        if let Some(value) = ctx.extensions.locale() {
            let Ok(caller) = ctx.caller.with_locale(value) else {
                return StatusCode::FORBIDDEN.into_response();
            };
            ctx.caller = caller;
        }
        request.extensions_mut().insert(ctx);
    }
    request.headers_mut().insert(
        INTERNAL_TRACE,
        done.operation.context().header().parse().unwrap(),
    );
    done.outcome = Outcome::Disconnected;
    let execute = async {
        let (parts, body) = request.into_parts();
        let Ok(bytes) = axum::body::to_bytes(body, gate.max).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let request = Request::from_parts(parts, Body::from(bytes));
        let ctx = request.extensions().get::<RequestContext>().cloned();
        if let Some(ctx) = ctx {
            REQUEST.scope(ctx, next.run(request)).await
        } else {
            next.run(request).await
        }
    };
    let Ok(response) = tokio::time::timeout_at(deadline, done.operation.in_context(execute)).await
    else {
        done.outcome = Outcome::Timeout;
        return StatusCode::GATEWAY_TIMEOUT.into_response();
    };
    let outcome = if response.status().is_success() {
        Outcome::Success
    } else if response.status().is_client_error() {
        Outcome::Rejected
    } else {
        Outcome::Failure
    };
    if response.body().is_end_stream() {
        done.outcome = outcome;
        return response;
    }
    response.map(|body| {
        Body::new(Finishing {
            body,
            completion: Some(done),
            deadline: Box::pin(tokio::time::sleep_until(deadline)),
            outcome,
        })
    })
}
