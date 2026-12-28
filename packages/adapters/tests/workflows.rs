use agent360_adapters::incoming::api::http::{self, IdentityVerifier};
use agent360_application::{VerifiedCaller, workflows::*};
use agent360_core::{Result, unix_time_ms};
use agent360_storage::MemoryRunStore;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request},
};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
struct Fixture;
impl IdentityVerifier for Fixture {
    fn verify(&self, h: &HeaderMap) -> Result<VerifiedCaller> {
        VerifiedCaller::new(
            h.get("x-fixture")
                .and_then(|v| v.to_str().ok())
                .unwrap_or(""),
        )
    }
}
async fn send(router: &Router, who: &str, path: &str, payload: Option<Value>) -> (u16, String) {
    let req = Request::builder()
        .uri(path)
        .method(if payload.is_some() { "POST" } else { "GET" })
        .header("x-fixture", who)
        .header("content-type", "application/json")
        .body(Body::from(payload.unwrap_or_default().to_string()))
        .unwrap();
    let response = router.clone().oneshot(req).await.unwrap();
    (
        response.status().as_u16(),
        String::from_utf8(
            to_bytes(response.into_body(), 1048576)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap(),
    )
}
#[tokio::test]
async fn publish_review_stream_and_revoke() -> Result<()> {
    let mut e = Engine::new(
        Arc::new(MemoryRunStore::default()),
        "app",
        "release",
        |id, p, _| {
            id == "alice" || id == "bob" && p != Permission::Publish && p != Permission::Schedule
        },
    )?;
    e.bind(
        "echo",
        Binding::typed::<String, String>("v1", true, |input, _| Ok(input))?,
    )?;
    let e = Arc::new(e);
    let router = http::workflows::router(e.clone(), Arc::new(Fixture));
    let definitions = "/v1/workflows/definitions";
    let batch = json!([{"id":"draft","version":"v1","input":{"type":"string"},"output":{"type":"string"},"steps":[{"id":"review","op":{"kind":"ask","prompt":"Review","answer":{"type":"string"}}},{"id":"echo","op":{"kind":"call","binding":"echo"}}]}]);
    assert_eq!(
        send(&router, "", definitions, Some(batch.clone())).await.0,
        401
    );
    assert_eq!(
        send(&router, "bob", definitions, Some(batch.clone()))
            .await
            .0,
        403
    );
    assert_eq!(
        send(&router, "alice", definitions, Some(batch)).await.0,
        200
    );
    let get = send(&router, "bob", "/v1/workflows/definitions/draft", None).await;
    assert_eq!(get.0, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&get.1).unwrap()["version"],
        "v1"
    );
    let start =
        json!({"id":"run","workflow":"draft","input":"text","deadline_ms":unix_time_ms()+120000});
    let run = send(&router, "alice", "/v1/workflows/runs", Some(start)).await;
    assert_eq!(run.0, 200, "{}", run.1);
    let path = "/v1/workflows/runs/run/answer";
    let answer = json!({"path":"root/review","revision":1,"value":"corrected"});
    assert_eq!(
        send(&router, "bob", path, Some(answer.clone())).await.0,
        403
    );
    let done = send(&router, "alice", path, Some(answer.clone())).await;
    assert_eq!(done.0, 200, "{}", done.1);
    assert_eq!(
        serde_json::from_str::<Value>(&done.1).unwrap()["output"],
        "corrected"
    );
    assert_ne!(send(&router, "alice", path, Some(answer)).await.0, 200);
    let events = "/v1/workflows/runs/run/events";
    assert_eq!(send(&router, "bob", events, None).await.0, 403);
    let stream = send(&router, "alice", events, None).await;
    assert_eq!(stream.0, 200);
    assert!(stream.1.contains("corrected") && stream.1.contains("finished"));
    let s = Agenda {
        id: "once".into(),
        workflow: "draft".into(),
        subject: "alice".into(),
        cadence: Cadence::Once { at_ms: 100 },
        input: json!("input"),
        state: json!({}),
        metadata: json!({}),
        timeout_ms: 5000,
        runner: "native".into(),
    };
    e.install_schedule(&VerifiedCaller::new("alice")?, s, 0)?;
    let url = "/v1/admin/schedules/once";
    assert_eq!(
        send(&router, "bob", url, Some(json!({"paused":true})))
            .await
            .0,
        403
    );
    assert_eq!(
        send(&router, "alice", url, Some(json!({"paused":true})))
            .await
            .0,
        200
    );
    let page = send(&router, "alice", "/v1/admin/schedules", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&page.1).unwrap()[0]["paused"],
        true
    );
    Ok(())
}

#[tokio::test]
async fn supervisor_recovers_due_and_stops_cleanly() -> Result<()> {
    let who = VerifiedCaller::new("worker")?;
    let e = Arc::new(Engine::new(
        Arc::new(MemoryRunStore::default()),
        "fixture",
        "v1",
        |id, _, _| id == "worker",
    )?);
    let definitions=serde_json::from_value(json!([{"id":"test","version":"v1","input":{"type":"string"},"output":{"type":"string"},"steps":[{"id":"finish","op":{"kind":"exit"}}]}])).unwrap();
    e.publish(&who, definitions)?;
    e.install_schedule(
        &who,
        Agenda {
            id: "due".into(),
            workflow: "test".into(),
            subject: "worker".into(),
            cadence: Cadence::Once { at_ms: 100 },
            input: json!("yes"),
            state: json!({}),
            metadata: json!({}),
            runner: "native".into(),
            timeout_ms: 30000,
        },
        1,
    )?;
    let (tx, rx) = tokio::sync::watch::channel(false);
    let task = http::workflows::supervise(
        e.clone(),
        who.clone(),
        vec!["due".into()],
        std::time::Duration::from_millis(100),
        rx,
        move |advanced, failed| {
            assert_eq!((advanced, failed), (1, 0));
            tx.send(true).unwrap();
        },
    );
    tokio::time::timeout(std::time::Duration::from_secs(4), task)
        .await
        .unwrap()?;
    let h = e.history(&who, "due", 0, 10)?;
    assert_eq!(h.history.len(), 1);
    assert_eq!(h.history[0].status, Some(Status::Succeeded));
    Ok(())
}
