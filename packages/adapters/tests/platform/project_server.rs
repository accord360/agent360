use super::*;
use axum::Router;
use http::server::*;
use std::{net::SocketAddr, time::Duration};
#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Estimate {
    #[schemars(range(min = 1, max = 100))]
    seats: u32,
}
#[derive(serde::Serialize, schemars::JsonSchema)]
struct Quote {
    #[schemars(range(max = 100))]
    total: u32,
    locale: String,
    caller: String,
}

struct Auth;
impl http::IdentityVerifier for Auth {
    fn verify(&self, h: &HeaderMap) -> Result<VerifiedCaller> {
        assert!(!h.contains_key("x-agent360-subject"));
        assert!(!h.contains_key("traceparent"));
        http::IdentityVerifier::verify(&Identity, h)
    }
    fn allows_route(&self, caller: &VerifiedCaller, app: &str, permission: &str) -> bool {
        app == "platform-test" && permission == "quotes.read" && caller.id() != "retry-owner"
    }
}
type Journal = Arc<Mutex<Vec<String>>>;
struct Layer(&'static str, Journal, bool);
impl Middleware for Layer {
    fn before(&self, ctx: &RequestContext, ext: &mut Extensions) -> Result<()> {
        self.1.lock().unwrap().push(self.0.into());
        if self.2 {
            return Err(agent360_core::Error("hidden".into()));
        }
        ext.set_locale(if ctx.caller().id() == "other" {
            "fr"
        } else {
            "en"
        })
    }
    fn after(&self, outcome: Outcome) {
        self.1
            .lock()
            .unwrap()
            .push(format!("{}:{outcome:?}", self.0));
    }
}
fn custom(path: &str) -> Route {
    Route::post::<Estimate, Quote>(path, |ctx, input| {
        if input.seats == 9 {
            return Err(agent360_core::Error("never print secret".into()));
        }
        if input.seats == 8 {
            std::thread::sleep(Duration::from_millis(80));
        }
        Ok(Quote {
            total: input.seats * 2,
            locale: ctx.extensions().locale().unwrap_or("unset").into(),
            caller: ctx.caller().id().into(),
        })
    })
    .require("quotes.read")
}
fn settings() -> ServerSettings {
    ServerSettings::local()
        .prefix("/api/")
        .authenticate(Auth)
        .max_body_bytes(256)
}
fn app() -> Arc<Application<'static, Arc<MemoryRunStore>>> {
    Arc::new(
        Application::from_config(config(
            Arc::new(MemoryRunStore::default()),
            Arc::new(Provider::default()),
        ))
        .unwrap(),
    )
}
fn req(path: &str, token: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(format!("/api{path}"))
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .header("x-agent360-subject", "forged")
        .header("traceparent", "forged")
        .body(Body::from(body.to_string()))
        .unwrap()
}
async fn call(router: Router, path: &str, token: &str, body: &str) -> (u16, Value) {
    let response = router.oneshot(req(path, token, body)).await.unwrap();
    let code = response.status().as_u16();
    let data = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert!(!String::from_utf8_lossy(&data).contains("never print"));
    (code, serde_json::from_slice(&data).unwrap_or(Value::Null))
}
#[test]
fn mount_refuses_bad_policy_before_serving() {
    for bad in [
        ServerSettings::local(),
        settings().max_body_bytes(0),
        settings().timeout(Duration::ZERO),
        settings().route(custom("/q/")).route(custom("/q")),
        settings().route(custom("/v1/admin")),
        settings().route(custom("/health")),
        settings().prefix("/studio"),
        settings().route(custom("/%76%31")),
        settings().prefix("/api/../"),
        settings().allow_origin("*"),
        settings().allow_origin("https://example.com/path"),
        settings().listen("0.0.0.0:8010".parse().unwrap()),
        settings().route(Route::post::<Estimate, u32>("/q", |_, _| Ok(1))),
    ] {
        assert!(bad.validate(Capabilities::STANDARD).is_err());
    }
    assert!(
        settings()
            .validate(Capabilities {
                cancellation: false,
                ..Capabilities::STANDARD
            })
            .is_err()
    );
    let mut hints = Extensions::default();
    assert!(hints.set_locale("user=admin").is_err());
}

#[tokio::test]
async fn hooks_unwind_and_scope_only_verified_requests() -> Result<()> {
    let journal = Journal::default();
    let denied = settings()
        .route(custom("/q"))
        .middleware(Layer("outer", journal.clone(), true))
        .middleware(Layer("inner", journal.clone(), false))
        .mount(app(), Capabilities::STANDARD)?;
    assert_eq!(call(denied, "/q", "fixture", r#"{"seats":1}"#).await.0, 403);
    assert_eq!(*journal.lock().unwrap(), ["outer", "outer:Rejected"]);
    journal.lock().unwrap().clear();
    let make = |reject| {
        settings()
            .route(custom("/q"))
            .middleware(Layer("outer", journal.clone(), false))
            .middleware(Layer("inner", journal.clone(), reject))
            .timeout(Duration::from_millis(40))
            .mount(app(), Capabilities::STANDARD)
    };
    let body = r#"{"seats":1}"#;
    assert_eq!(call(make(true)?, "/q", "fixture", body).await.0, 403);
    assert_eq!(
        *journal.lock().unwrap(),
        ["outer", "inner", "inner:Rejected", "outer:Rejected"]
    );
    let router = make(false)?;
    for (input, status, terminal) in [
        (body, 200, "Success"),
        (r#"{"seats":9}"#, 500, "Failure"),
        (r#"{"seats":8}"#, 504, "Timeout"),
    ] {
        journal.lock().unwrap().clear();
        assert_eq!(call(router.clone(), "/q", "fixture", input).await.0, status);
        assert_eq!(
            journal.lock().unwrap()[2..],
            [format!("inner:{terminal}"), format!("outer:{terminal}")]
        );
    }
    let (a, b) = tokio::join!(
        call(router.clone(), "/q", "fixture", body),
        call(router.clone(), "/q", "other", body)
    );
    assert_eq!(a.1, json!({"caller":"http-caller","locale":"en","total":2}));
    assert_eq!(b.1, json!({"caller":"other","locale":"fr","total":2}));
    journal.lock().unwrap().clear();
    let stream = router
        .oneshot(req(
            "/v1/agents/sales/chat/stream",
            "fixture",
            r#"{"event_id":"drop","thread":"local","content":"hello"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(stream.status(), 200);
    assert_eq!(journal.lock().unwrap().len(), 2);
    drop(stream);
    assert_eq!(
        *journal.lock().unwrap(),
        ["outer", "inner", "inner:Disconnected", "outer:Disconnected"]
    );
    Ok(())
}

struct Supplied(tokio::sync::oneshot::Sender<Router>);
impl HostAdapter for Supplied {
    fn capabilities(&self) -> Capabilities {
        Capabilities::STANDARD
    }
    async fn serve(self, _: SocketAddr, r: Router) -> Result<()> {
        self.0
            .send(r)
            .map_err(|_| agent360_core::Error("mount cancelled".into()))
    }
}
#[tokio::test]
async fn default_and_supplied_mounts_share_typed_operations_and_chat() -> Result<()> {
    for supplied in [false, true] {
        let policy = settings()
            .route(custom("/quote/"))
            .allow_origin("https://studio.example");
        let router = if supplied {
            let (tx, rx) = tokio::sync::oneshot::channel();
            policy.serve_with(app(), Supplied(tx)).await?;
            rx.await.unwrap()
        } else {
            policy.mount(app(), DefaultHost.capabilities())?
        };
        for (input, expected) in [
            (r#"{"seats":2}"#, 200),
            (r#"{"seats":0}"#, 422),
            (r#"{"seats":90}"#, 500),
            (r#"{"seats":2,"role":"admin"}"#, 422),
        ] {
            assert_eq!(
                call(router.clone(), "/quote", "fixture", input).await.0,
                expected
            );
        }
        for (token, expected) in [("unknown", 401), ("retry", 403)] {
            assert_eq!(
                call(router.clone(), "/quote", token, r#"{"seats":2}"#)
                    .await
                    .0,
                expected
            );
        }
        let mut request = req("/quote", "fixture", r#"{"seats":2}"#);
        request
            .headers_mut()
            .insert("origin", "https://not-allowed.example".parse().unwrap());
        assert_eq!(router.clone().oneshot(request).await.unwrap().status(), 403);
        assert_eq!(
            call(router.clone(), "/quote", "fixture", &"a".repeat(257))
                .await
                .0,
            413
        );
        assert_eq!(
            call(router.clone(), "/v1/admin/component-test", "fixture", "{}")
                .await
                .0,
            404
        );
        let body = r#"{"event_id":"item","thread":"demo","content":"hello"}"#;
        let (status, value) = call(router.clone(), "/v1/agents/sales/chat", "fixture", body).await;
        assert_eq!(status, 200, "{value}");
        let run = value["run"]["id"].as_str().unwrap();
        assert_eq!(
            call(
                router.clone(),
                "/v1/agents/sales/chat/stream",
                "fixture",
                body
            )
            .await
            .0,
            200
        );
        assert_eq!(
            call(
                router.clone(),
                &format!("/v1/runs/{run}/cancel"),
                "unknown",
                "{}"
            )
            .await
            .0,
            401
        );
        let (code, cancel) = call(
            router.clone(),
            &format!("/v1/runs/{run}/cancel"),
            "fixture",
            "{}",
        )
        .await;
        assert_eq!(code, 200, "{cancel}");
        assert_eq!(cancel["requested"], true);
        assert_eq!(cancel["run"]["id"], run);
        assert_eq!(cancel["run"]["status"], value["run"]["status"]);
    }
    Ok(())
}
