//! The browser owns an opaque session. Harnesses retain all runtime authority.
pub mod connector;
mod gateway;
mod source;
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode as Code, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Code>;
const DENIED: Code = Code::FORBIDDEN;
const INVALID: Code = Code::BAD_REQUEST;
const OFFLINE: Code = Code::SERVICE_UNAVAILABLE;
const EXPIRED: Code = Code::UNAUTHORIZED;
const STALE: Code = Code::CONFLICT;
fn var(k: &str) -> Option<String> {
    env::var(k).ok().filter(|v| !v.is_empty())
}
fn entropy<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("OS randomness");
    b
}
fn random() -> String {
    URL_SAFE_NO_PAD.encode(entropy::<32>())
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn require(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or(DENIED)
}
fn origin(s: &str) -> Result<Url> {
    let u = Url::parse(s).map_err(|_| INVALID)?;
    require(
        u.origin().ascii_serialization() == s
            && (u.scheme() == "https"
                || u.scheme() == "http"
                    && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))),
    )?;
    Ok(u)
}
fn client(socket: Option<&PathBuf>) -> Result<Client> {
    let mut b = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(15));
    if let Some(p) = socket {
        require(p.is_absolute())?;
        b = b.unix_socket(p.to_owned());
    }
    b.build().map_err(|_| OFFLINE)
}
#[derive(Default, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
struct Target {
    socket: Option<PathBuf>,
    server: Option<String>,
    writer: Option<PathBuf>,
    sync_writer: Option<PathBuf>,
    #[serde(skip)]
    selection: Option<agent360_sdk::workspace::Selection>,
    reader: Option<PathBuf>,
    public: String,
    application: String,
    project: String,
    directory: String,
    revision: String,
    index_digest: String,
    entry_digest: String,
}
#[derive(Clone)]
struct Host {
    cfg: Target,
    client: Client,
    base: String,
}
impl Host {
    fn new(mut cfg: Target) -> Result<Self> {
        require(cfg.socket.is_some() != cfg.server.is_some())?;
        let base = cfg
            .server
            .clone()
            .unwrap_or_else(|| "http://localhost".into());
        origin(&base)?;
        if cfg.public.is_empty() {
            cfg.public = base.clone();
        }
        origin(&cfg.public)?;
        Ok(Self {
            client: client(cfg.socket.as_ref())?,
            cfg,
            base,
        })
    }
    fn local(&self) -> bool {
        self.cfg.socket.is_some()
            || self.base.starts_with("http://127.0.0.1:")
            || self.base.starts_with("http://localhost:")
    }
    fn granted(&self) -> bool {
        let Some(selection) = &self.cfg.selection else {
            return true;
        };
        agent360_sdk::workspace::Inventory::configured()
            .ok()
            .flatten()
            .is_some_and(|inv| inv.projects.contains(selection))
    }
    fn verify(&self, app: &Value) -> Result<()> {
        let t = &self.cfg;
        if !t.application.is_empty() {
            require(
                app["application"] == t.application
                    && app["workspace"]["tenant"] == "local"
                    && app["workspace"]["environment"] == "development"
                    && app["workspace"]["project"] == t.project,
            )?;
        }
        if !t.revision.is_empty() || (!t.index_digest.is_empty() && app["sources"].is_object()) {
            let s = &app["sources"];
            require(
                s["project"] == t.application
                    && s["index_digest"] == t.index_digest
                    && s["entries"][format!("application/{}", t.application)]["files"][0]["digest"]
                        == t.entry_digest,
            )?;
        }
        Ok(())
    }
}
struct Session {
    host: Arc<Host>,
    token: String,
    actor: String,
    until: Instant,
    stop: tokio::sync::watch::Sender<bool>,
}
impl Session {
    fn active(&self) -> bool {
        !*self.stop.borrow() && self.until > Instant::now()
    }
    fn invalidate(&self) {
        self.stop.send_replace(true);
    }
}
struct Studio {
    origin: String,
    assets: PathBuf,
    targets: BTreeMap<String, Arc<Host>>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    sources: source::Store,
}
type App = Arc<Studio>;
fn cookie<'a>(h: &'a HeaderMap, key: &str) -> Option<&'a str> {
    h.get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}
impl Studio {
    fn check(&self, h: &HeaderMap, post: bool) -> Result<()> {
        require(
            h.get(header::HOST)
                .is_some_and(|v| v == self.origin.split_once("://").unwrap().1)
                && (!post
                    || h.get(header::ORIGIN)
                        .is_some_and(|v| v == self.origin.as_str())),
        )
    }
    fn set_cookie(&self, r: &mut Response, key: &str, value: &str, age: u64) {
        let secure = if self.origin.starts_with("https:") {
            "; Secure"
        } else {
            ""
        };
        let same = if key == "agent360-attempt" {
            "Lax"
        } else {
            "Strict"
        };
        let v = format!("{key}={value}; Path=/; Max-Age={age}; HttpOnly; SameSite={same}{secure}");
        r.headers_mut()
            .append(header::SET_COOKIE, v.parse().unwrap());
    }
    fn drop_session(&self, id: &str) {
        if let Some(s) = self.sessions.lock().unwrap().remove(id) {
            s.invalidate();
        }
    }
}
fn failure(code: Code) -> Response {
    let error = match code.as_u16() {
        400 => "Invalid Studio request.",
        401 => "Reconnect to Studio to continue.",
        403 => "Access denied for this project.",
        404 => "Requested resource unavailable.",
        409 => "The project, draft or review changed. Refresh before retrying.",
        412 => "The installation does not match the configured workspace.",
        422 => "Check the selected inputs and registered configuration.",
        428 => "Confirm the operation before proceeding.",
        429 => "Too many requests. Try again later.",
        _ => "Service unavailable. Check the selected harness or connector.",
    };
    (code, Json(json!({"error":error,"request_id":random()}))).into_response()
}
async fn route(
    State(app): State<App>,
    Path(action): Path<String>,
    h: HeaderMap,
    body: std::result::Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let result = async {
        app.check(&h, true)?;
        let Json(data) = body.map_err(|_| INVALID)?;
        if action == "source" {
            return source::handle(&app, &h, data).await;
        }
        let input = serde_json::from_value(data).map_err(|_| INVALID)?;
        gateway::execute(&app, &h, &action, input).await
    }
    .await;
    let mut r = result.unwrap_or_else(failure);
    r.headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    r
}
async fn ready(State(app): State<App>) -> Code {
    for host in app.targets.values() {
        if let Some(path) = &host.cfg.socket
            && tokio::time::timeout(
                Duration::from_secs(1),
                tokio::net::UnixStream::connect(path),
            )
            .await
            .ok()
            .and_then(|x| x.ok())
            .is_none()
        {
            return OFFLINE;
        }
    }
    Code::OK
}
async fn asset(State(app): State<App>, uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let nav = matches!(
        path,
        "" | "agents"
            | "workflows"
            | "triggered-workflows"
            | "tools"
            | "steps"
            | "triggers"
            | "runs"
            | "settings"
            | "evals"
            | "mcp-servers"
            | "components"
            | "connect-project"
    ) || path.strip_prefix("runs/").is_some_and(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    });
    let file = if nav { "index.html" } else { path };
    if !file.split('/').all(|s| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return failure(Code::NOT_FOUND);
    }
    let mime = match file.rsplit('.').next() {
        Some("html") if file == "index.html" => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js" | "mjs") => "text/javascript",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("webmanifest") => "application/manifest+json",
        _ => return failure(Code::NOT_FOUND),
    };
    let src = app.assets.join(file);
    if tokio::fs::canonicalize(&src).await.ok() != Some(src.clone()) {
        return failure(Code::NOT_FOUND);
    }
    match tokio::fs::read(src).await {
        Ok(body) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            body,
        )
            .into_response(),
        Err(_) => failure(Code::NOT_FOUND),
    }
}
fn router(app: App) -> Router {
    Router::new()
        .route("/api/studio/v1/{action}", post(route))
        .route("/auth/github/callback", get(source::callback))
        .route("/ready", get(ready))
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(1_048_576))
        .with_state(app)
}
fn settings() -> Result<App> {
    let base = var("STUDIO_ORIGIN").unwrap_or("http://127.0.0.1:3612".into());
    origin(&base)?;
    let assets =
        PathBuf::from(var("STUDIO_ASSETS").unwrap_or("apps/studio-web/dist/client".into()))
            .canonicalize()
            .map_err(|_| OFFLINE)?;
    require(assets.join("index.html").is_file())?;
    let mut targets: BTreeMap<String, Target> = if let Some(s) = var("AGENT360_STUDIO_TARGETS") {
        serde_json::from_str(&s).map_err(|_| INVALID)?
    } else {
        let socket = var("AGENT360_STUDIO_SOCKET").map(PathBuf::from);
        let server = socket
            .is_none()
            .then(|| var("AGENT360_SERVER").unwrap_or_else(|| "http://127.0.0.1:3600".into()));
        let mut targets = BTreeMap::from([(
            "default".into(),
            Target {
                socket,
                server,
                application: var("AGENT360_SOURCE_PROJECT").unwrap_or_default(),
                project: "default".into(),
                public: var("AGENT360_PUBLIC_API").unwrap_or_default(),
                sync_writer: var("AGENT360_STUDIO_SYNC_WRITER").map(Into::into),
                writer: var("AGENT360_STUDIO_WRITER").map(Into::into),
                reader: var("AGENT360_STUDIO_READER").map(Into::into),
                ..Default::default()
            },
        )]);
        if let Some(extra) = var("AGENT360_STUDIO_CONNECTIONS") {
            for (key, server) in
                serde_json::from_str::<BTreeMap<String, String>>(&extra).map_err(|_| INVALID)?
            {
                require(key != "default")?;
                targets.insert(
                    key,
                    Target {
                        server: Some(server),
                        ..Default::default()
                    },
                );
            }
        }
        targets
    };
    if let Some(inv) = agent360_sdk::workspace::Inventory::configured().map_err(|_| DENIED)? {
        let mut granted = BTreeMap::new();
        for item in inv.projects {
            let id = item.binding.id.clone();
            if let Some(mut t) = targets.remove(&id) {
                t.selection = Some(item.clone());
                t.directory = item.binding.root;
                t.project = id.clone();
                t.application = item.binding.application;
                t.revision = item.revision;
                t.index_digest = item.index_digest;
                t.entry_digest = item.entry_digest;
                granted.insert(id, t);
            }
        }
        targets = granted;
    }
    require(!targets.is_empty())?;
    let mut destinations = std::collections::HashSet::new();
    for t in targets.values() {
        require(destinations.insert((t.socket.clone(), t.server.clone())))?;
        if t.selection.is_some()
            && let Some(server) = &t.server
        {
            require(matches!(
                origin(server)?.host_str(),
                Some("127.0.0.1" | "[::1]")
            ))?;
        }
        if t.writer.is_some() || t.sync_writer.is_some() {
            require(
                matches!(origin(&base)?.host_str(), Some("127.0.0.1" | "[::1]"))
                    && !t.application.is_empty()
                    && t.writer.is_some() != t.sync_writer.is_some(),
            )?;
        }
    }
    let targets = targets
        .into_iter()
        .map(|(id, t)| Ok((id, Arc::new(Host::new(t)?))))
        .collect::<Result<_>>()?;
    Ok(Arc::new(Studio {
        origin: base,
        assets,
        targets,
        sessions: Mutex::default(),
        sources: Default::default(),
    }))
}
async fn shutdown_signal() {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("signal handler");
    tokio::select! {
        _ = terminate.recv() => {},
        _ = tokio::signal::ctrl_c() => {},
    }
}

pub async fn serve() -> std::io::Result<()> {
    let app = settings()
        .map_err(|_| std::io::Error::other("Invalid Studio assets, grants, targets or origin"))?;
    let addr =
        var("HOST").unwrap_or("127.0.0.1".into()) + ":" + &var("PORT").unwrap_or("3612".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, router(app.clone()))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            for s in app.sessions.lock().unwrap().values() {
                s.invalidate();
            }
        })
        .await
}

pub use source::approve;

#[cfg(test)]
mod tests;
