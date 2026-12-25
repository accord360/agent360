use agent360_adapters::{
    connections::*,
    incoming::api::{http::HeaderMap, slack_auth::SlackSigningVerifier},
};
use agent360_application::delegation::*;
use agent360_core::{
    EvidenceEnvironment::Offline, ExecutionControl, Result, evidence::*, unix_time_ms,
};
use agent360_storage::MemoryRunStore;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;
#[test]
fn classified_route_rejects_uncertain_retry_and_untrusted_roles() -> Result<()> {
    let b = Binding {
        adapter: "fixture".into(),
        target: "model".into(),
        role: Role::Chat,
        version: "1".into(),
        protocol: "v1".into(),
    };
    let mut c = Catalog::default();
    c.register(Descriptor {
        binding: b.clone(),
        max_items: 1,
        cancellation: true,
        support: Support::Declared,
    })?;
    c.record(Evidence {
        binding: b.clone(),
        passed: true,
        environment: Offline,
        suite: "chat".into(),
    })?;
    let grants = [b.clone()].into();
    let d = c.scoped(&grants);
    let routes = [9, 1, 1].map(|cost| Route {
        alias: "help".into(),
        binding: b.clone(),
        cost,
    });
    let mut charges = 0;
    assert_eq!(
        route::<()>("help", Role::Chat, 1, &d, Offline, &routes, |_| {
            charges += 1;
            Err(RouteError::Uncertain)
        }),
        Err(RouteError::Uncertain)
    );
    assert_eq!(charges, 1);
    let labels = ["sales".into()].into();
    assert_eq!(
        classify(&labels, "invalid", 1., 0.8),
        Classification::Invalid
    );
    assert_eq!(
        classify(&labels, "sales", 0.2, 0.8),
        Classification::Abstain
    );
    let offers =
        [Protocol::McpTool, Protocol::A2aTask, Protocol::AcpSession].map(|protocol| Offer {
            operation: "query".into(),
            protocol,
            version: "v1".into(),
            input: json!({"type":"object"}),
        });
    for o in &offers {
        let peer = Peer {
            id: "fixture".into(),
            protocol: o.protocol,
            version: "v1".into(),
        };
        assert_eq!(peer.discover(&offers, |_, _, _, _| true).len(), 1);
        assert!(peer.discover(&offers, |_, _, _, _| false).is_empty());
    }
    Ok(())
}
#[test]
fn signed_origin_delegates_once_and_checks_connection_rotation() -> Result<()> {
    let verifier = SlackSigningVerifier::with_clock("fixture", || 123)?;
    let body = br#"{"user":"a","thread":"t","connection":"c","event":"e"}"#;
    let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture").unwrap();
    mac.update(b"v0:123:");
    mac.update(body);
    let signature = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut h = HeaderMap::new();
    h.insert("x-slack-request-timestamp", "123".parse().unwrap());
    h.insert(
        "x-slack-signature",
        format!("v0={signature}").parse().unwrap(),
    );
    let store = MemoryRunStore::default();
    let channel = Channel {
        tenant: "a",
        connection: "c",
        verifier: &verifier,
        store: &store,
    };
    let owner = |user: &str, thread: &str| user == "a" && thread == "t";
    assert!(
        channel
            .reply(&h, b"changed", owner, |_, _, _| panic!())
            .is_err()
    );
    let mut services = Connections::default();
    let permissions = || ["reply".into()].into();
    services.install(
        "a",
        "chat",
        permissions(),
        unix_time_ms() + 60000,
        "test-only".into(),
    )?;
    let lease = services.lease("a", "chat", permissions())?;
    let stop = ExecutionControl::default();
    let mut root = Supervisor::root(
        "root".into(),
        [
            "reply".into(),
            "delegate/sales".into(),
            "delegate/root".into(),
        ]
        .into(),
        2,
        stop.clone(),
    );
    assert!(root.delegate("sales", permissions(), 3).is_err());
    assert!(root.delegate("sales", ["extra".into()].into(), 1).is_err());
    let mut sends = 0;
    let receipt = channel.reply(&h, body, owner, |user, thread, event| {
        assert_eq!((user, thread, event), ("a", "t", "e"));
        let mut child =
            root.delegate("sales", ["reply".into(), "delegate/root".into()].into(), 2)?;
        assert!(child.delegate("root", permissions(), 1).is_err());
        child.execute("reply", |_| {
            services.send(&lease, "reply", |_| {
                sends += 1;
                Ok(())
            })
        })?;
        stop.cancel();
        assert!(child.execute::<()>("reply", |_| panic!()).is_err());
        Ok("receipt-e".into())
    })?;
    assert_eq!(channel.reply(&h, body, owner, |_, _, _| panic!())?, receipt);
    assert_eq!(sends, 1);
    services.install(
        "a",
        "chat",
        permissions(),
        unix_time_ms() + 60000,
        "rotated".into(),
    )?;
    assert!(services.send(&lease, "reply", |_| panic!()).is_err());
    let next = services.lease("a", "chat", permissions())?;
    services.revoke("a", "chat");
    assert!(services.send(&next, "reply", |_| panic!()).is_err());
    Ok(())
}
