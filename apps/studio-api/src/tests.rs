use super::*;
use axum::{body::to_bytes, http::Request};
use futures_util::StreamExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;
const ORIGIN: &str = "http://127.0.0.1:3612";
#[derive(Default)]
struct Harness {
    posts: AtomicUsize,
    version: AtomicUsize,
}
async fn mock(State(s): State<Arc<Harness>>, req: Request<Body>) -> Response {
    let path = req.uri().path();
    if req.headers().get("authorization").unwrap() != "Bearer fixture" {
        return DENIED.into_response();
    }
    if req.method() == "POST" {
        s.posts.fetch_add(1, Ordering::SeqCst);
    }
    let response = match path {
        "/v1/admin/capabilities" => {
            json!({"version":"v1","viewer":if s.version.load(Ordering::SeqCst)>0{"changed"}else{"viewer"},"read":true,"traces":true,"agent_tests":true,"live_confirmation":true,"edit":true,"preview":true,"publish":true,"full_catalog":true,"reviewed_deployment":true,"managed":true,"deployment":true,"authoring":true})
        }
        "/v1/admin/projects" => json!([]),
        "/v1/admin/runs/search" => {
            assert_eq!(req.method(), "POST");
            assert!(req.uri().query().is_none());
            let body = to_bytes(req.into_body(), 4096).await.unwrap();
            json!({"filters": serde_json::from_slice::<Value>(&body).unwrap()})
        }
        "/v1/admin/application" => {
            json!({"application":"demo","workspace":{"project":"default","tenant":"local","environment":"development"}})
        }
        "/v1/admin/agents/agent%2Fdemo/surfaces/fixture" => {
            json!({"kind":"slack","ready":true,"secret":"never-expose"})
        }
        "/v1/admin/runs/fixture/events" => {
            assert_eq!(req.headers()["last-event-id"], "2");
            return (
                [(header::CONTENT_TYPE, "text/event-stream")],
                "id: 3\ndata: {\"sequence\":3}\n\nid: 4\ndata: {\"sequence\":4}\n\n",
            )
                .into_response();
        }
        "/v1/admin/agent-tests/stream" => {
            let frames = futures_util::stream::iter([
                Ok::<_, std::io::Error>("data: 1\n\n"),
                Ok("data: 2\n\n"),
            ])
            .chain(futures_util::stream::pending());
            return (
                [(header::CONTENT_TYPE, "text/event-stream")],
                Body::from_stream(frames),
            )
                .into_response();
        }
        "/v1/admin/schedules/rejected" => {
            return (Code::INTERNAL_SERVER_ERROR, "never-expose").into_response();
        }
        "/v1/admin/playground" | "/v1/admin/message-action" | "/v1/admin/component-test" => {
            assert_eq!(req.headers()["x-studio-confirmation"], "approved");
            json!({})
        }
        _ => json!({"path":req.uri().to_string()}),
    };
    Json(response).into_response()
}
struct Fixture {
    app: App,
    mock: Arc<Harness>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
        let _ = std::fs::remove_dir_all(&self.app.assets);
    }
}
impl Fixture {
    async fn new() -> Self {
        let assets = env::temp_dir().join(random());
        std::fs::create_dir(&assets).unwrap();
        std::fs::write(assets.join("index.html"), "studio").unwrap();
        let assets = assets.canonicalize().unwrap();
        let mock = Arc::new(Harness::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
        let service = Router::new().fallback(self::mock).with_state(mock.clone());
        let task = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        let host = Arc::new(
            Host::new(Target {
                server: Some(server),
                ..Default::default()
            })
            .unwrap(),
        );
        let app = Arc::new(Studio {
            assets,
            targets: BTreeMap::from([("default".into(), host.clone()), ("other".into(), host)]),
            origin: ORIGIN.into(),
            sessions: Mutex::default(),
            sources: Default::default(),
        });
        Self { app, mock, task }
    }
    async fn req(&self, action: &str, cookie: &str, input: Value) -> Response {
        let req = Request::post(format!("/api/studio/v1/{action}"))
            .header("content-type", "application/json")
            .header("origin", ORIGIN)
            .header("host", "127.0.0.1:3612")
            .header("cookie", cookie)
            .body(Body::from(input.to_string()))
            .unwrap();
        router(self.app.clone()).oneshot(req).await.unwrap()
    }
    async fn login(&self) -> String {
        let res = self.req("connect", "", json!({"token":"fixture"})).await;
        assert_eq!(res.status(), 200);
        let value = res.headers()["set-cookie"].to_str().unwrap();
        assert!(value.contains("HttpOnly; SameSite=Strict") && !value.contains("fixture"));
        value.split(';').next().unwrap().into()
    }
}
async fn bytes(r: Response) -> String {
    String::from_utf8(to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap()
}
#[tokio::test]
async fn contract() {
    let f = Fixture::new().await;
    let sid = f.login().await;
    let cases: Vec<Value> = serde_json::from_str(include_str!("../tests/contract.json")).unwrap();
    assert_eq!(cases.len(), gateway::ACTIONS.len());
    for case in cases {
        let action = case["action"].as_str().unwrap();
        assert!(gateway::ACTIONS.contains(&action));
        let own = if action == "connect" || action == "disconnect" {
            f.login().await
        } else {
            sid.clone()
        };
        let res = f.req(action, &own, case["request"].clone()).await;
        assert_eq!(
            res.status().as_u16(),
            case["status"].as_u64().unwrap() as u16,
            "{action}"
        );
        if action == "test-stream" {
            continue;
        }
        let body = bytes(res).await;
        assert!(!body.contains("never-expose"));
        if action == "search-runs" {
            let result: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(result["filters"], case["request"]["config"]);
        }
        if action == "run-events" {
            assert_eq!(body, "[{\"sequence\":3},{\"sequence\":4}]");
        }
    }
}
#[tokio::test]
async fn navigation_and_origin() {
    let f = Fixture::new().await;
    for (path, code) in [
        ("/ready", 200),
        ("/agents", 200),
        ("/runs/abc", 200),
        ("/triggered-workflows?tab=graph", 200),
        ("/assets/missing.js", 404),
        ("/api/studio/no", 404),
        ("/auth/github/callback", 403),
    ] {
        let req = Request::get(path)
            .header("host", "127.0.0.1:3612")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            router(f.app.clone()).oneshot(req).await.unwrap().status(),
            code
        );
    }
    let bad = Request::post("/api/studio/v1/connect")
        .header("host", "127.0.0.1:3612")
        .header("origin", "https://untrusted.test")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(
        router(f.app.clone()).oneshot(bad).await.unwrap().status(),
        403
    );
    assert_eq!(f.req("typo", "", json!({})).await.status(), 404);
    assert_eq!(
        f.req(
            "connect",
            "",
            json!({"token":"fixture","server":"http://bad"})
        )
        .await
        .status(),
        400
    );
    assert_eq!(
        f.req("connect", "", json!({"token":"fixture","key":"bad"}))
            .await
            .status(),
        403
    );
    assert!(
        Host::new(Target {
            server: Some("http://untrusted.test".into()),
            ..Default::default()
        })
        .is_err()
    );
    let offline = Host::new(Target {
        socket: Some(f.app.assets.join("missing.sock")),
        ..Default::default()
    })
    .unwrap();
    let mut f = f;
    Arc::get_mut(&mut f.app)
        .unwrap()
        .targets
        .insert("missing".into(), Arc::new(offline));
    assert_eq!(ready(State(f.app.clone())).await, OFFLINE);
}
#[tokio::test]
async fn scope_and_redaction() {
    let f = Fixture::new().await;
    let sid = f.login().await;
    assert_eq!(
        f.req("playground", &sid, json!({"config":{}}))
            .await
            .status(),
        428
    );
    assert_eq!(
        f.req("detail", &sid, json!({"key":"agent/.."}))
            .await
            .status(),
        400
    );
    let res = f
        .req(
            "schedule-status",
            &sid,
            json!({"id":"rejected","config":{"paused":true}}),
        )
        .await;
    assert_eq!(res.status(), 502);
    let body = bytes(res).await;
    assert!(!body.contains("never-expose") && body.contains("request_id"));
    assert_eq!(f.mock.posts.load(Ordering::SeqCst), 1);
    let next = f
        .req("connect", &sid, json!({"token":"fixture","key":"other"}))
        .await;
    assert_eq!(next.status(), 200);
    assert_eq!(f.req("catalog", &sid, json!({})).await.status(), 401);
    let sid = f.login().await;
    f.mock.version.store(1, Ordering::SeqCst);
    assert_eq!(f.req("save", &sid, json!({})).await.status(), 403);
    assert_eq!(f.req("save", &sid, json!({})).await.status(), 401);
    assert_eq!(f.mock.posts.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn streaming_stops_before_upstream_finishes() {
    let f = Fixture::new().await;
    let sid = f.login().await;
    let res = f.req("test-stream", &sid, json!({"config":{}})).await;
    assert_eq!(res.status(), 200);
    let mut stream = res.into_body().into_data_stream();
    let mut output = Vec::new();
    tokio::time::timeout(Duration::from_secs(1), async {
        while output.len() < 18 {
            output.extend_from_slice(&stream.next().await.unwrap().unwrap())
        }
    })
    .await
    .unwrap();
    assert_eq!(output, b"data: 1\n\ndata: 2\n\n");
    f.req("disconnect", &sid, json!({})).await;
    assert!(
        tokio::time::timeout(Duration::from_secs(1), stream.next())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn expired_sessions_and_replayed_callbacks_have_no_effects() {
    let f = Fixture::new().await;
    let sid = f.login().await;
    let id = sid.split_once('=').unwrap().1;
    Arc::get_mut(f.app.sessions.lock().unwrap().get_mut(id).unwrap())
        .unwrap()
        .until = Instant::now();
    assert_eq!(f.req("save", &sid, json!({})).await.status(), 401);
    assert_eq!(f.mock.posts.load(Ordering::SeqCst), 0);
    let incoming = Request::get("/auth/github/callback?state=invalid&code=fixture")
        .header("host", "127.0.0.1:3612")
        .header("cookie", "agent360-attempt=expired")
        .body(Body::empty())
        .unwrap();
    let response = router(f.app.clone()).oneshot(incoming).await.unwrap();
    assert_eq!(response.status(), 403);
    assert_eq!(response.headers()["referrer-policy"], "no-referrer");
}
#[tokio::test]
async fn disconnect_releases_stream_and_drops_old_project() {
    let f = Fixture::new().await;
    let sid = f.login().await;
    let response = f.req("test-stream", &sid, json!({"config":{}})).await;
    let mut stream = response.into_body().into_data_stream();
    assert!(stream.next().await.is_some());
    f.req("connect", &sid, json!({"key":"other","token":"fixture"}))
        .await;
    assert!(
        tokio::time::timeout(Duration::from_secs(1), stream.next())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        f.req("trace", &sid, json!({"id":"fixture"})).await.status(),
        401
    );
}
