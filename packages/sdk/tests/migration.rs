use agent360_sdk::{Invocation, MemoryRunStore, Result, StateStore, migration::audit_execution};
use serde_json::{Value, json};

fn example(store: &dyn StateStore) -> Result<()> {
    let app = "gtm-agents-demo";
    let releases = ["demo-v1", "demo-v2", "demo-v3", "demo-v4"];
    let manifest = releases.map(|r| (r, "gtm-flow", if r == "demo-v1" { "2" } else { "3" }));
    let mut expected = Vec::new();
    for (i, release) in releases.iter().enumerate() {
        let id = format!("run-{i}");
        let run = json!({
            "schema_version":1,"id":id,"workflow":"gtm-flow","version":manifest[i].2,
            "release":release,"input":"private-request","status":if i==1 {"waiting_for_approval"} else {"succeeded"},
            "context":Invocation{application:app.into(),caller:"private-subject".into(),..Default::default()},
            "events":[],"steps":{"main/1:answer":{
                "node":"answer","version":"1","input":null,"status":"saved","attempts":2,"order":1,
                "approval":{"reviewer":"private-subject","action":{},"decision":(i!=1).then_some(true)}
            }}
        });
        store.compare_exchange("execution:gtm-agents-demo", &id, None, run.clone())?;
        expected.push((id, run));
    }
    let mut foreign = expected[0].1.clone();
    foreign["context"]["application"] = json!("other");
    foreign["id"] = json!("foreign");
    store.compare_exchange("execution:other", "foreign", None, foreign)?;
    for i in [0, 3] {
        let key = json!([format!("run-{i}"), "main/2:delivery", "slack-notifications"]).to_string();
        store.compare_exchange("delivery:gtm-agents-demo",&key,None,json!({
            "request":{"idempotency_key":key,"recipient":"private-recipient","content":"private-content"},
            "outcome":(i==0).then_some(json!({"kind":"delivered","receipt":{"id":"private-receipt","metadata":null}}))
        }))?;
    }
    let report = audit_execution(store, app, &manifest)?;
    assert_eq!(report.releases.len(), 4);
    assert_eq!(report.unclassified, 0);
    assert_eq!(report.releases["demo-v1"].receipts, 1);
    assert_eq!(report.releases["demo-v2"].pending_approvals, 1);
    assert_eq!(report.releases["demo-v2"].attempts, 2);
    assert_eq!(report.releases["demo-v4"].unresolved_deliveries, 1);
    assert!(report.blocks_retirement());
    assert!(!format!("{report:?}").contains("private-"));
    for (key, value) in &expected {
        let after = store.load("execution:gtm-agents-demo", key)?.unwrap();
        assert_eq!(after.revision, 1);
        assert_eq!(after.value, *value);
    }
    assert_eq!(audit_execution(store, app, &manifest[..3])?.unclassified, 2);
    let mut unknown: Value = expected[0].1.clone();
    unknown["schema_version"] = json!(8);
    unknown["id"] = json!("unknown");
    store.compare_exchange("execution:gtm-agents-demo", "unknown", None, unknown)?;
    let mut malformed = expected[0].1.clone();
    malformed["id"] = json!("bad");
    malformed["steps"] = json!("bad");
    store.compare_exchange("execution:gtm-agents-demo", "bad", None, malformed)?;
    let audit = audit_execution(store, app, &manifest)?;
    assert_eq!(audit.unclassified, 2);
    assert!(audit.blocks_retirement());
    Ok(())
}

#[test]
fn scoped_release_audit() -> Result<()> {
    example(&MemoryRunStore::default())?;
    example(&agent360_sdk::SqliteStore::open(":memory:")?)
}

#[test]
fn backup_fences_unknown_changes_and_ambiguous_delivery_before_writes() -> Result<()> {
    use agent360_sdk::migration::{port_execution, verify_backup};
    let manifest = [("release", "intake", "2")];
    let app = "example";
    let scope = "execution:example";
    let row = json!({"schema_version":1,"id":"r","workflow":"intake","version":"2",
        "release":"release","input":"private","status":"waiting_for_approval",
        "context":Invocation{application:app.into(),caller:"subject".into(),..Default::default()},
        "events":[],"steps":{}});
    for case in [
        "scope", "release", "future", "field", "missing", "receipt", "revision", "valid",
    ] {
        let active = MemoryRunStore::default();
        let snapshot = MemoryRunStore::default();
        for store in [&snapshot, &active] {
            let mut original = row.clone();
            match case {
                "scope" => original["context"]["application"] = json!("neighbor"),
                "release" => original["version"] = json!("3"),
                "future" => original["schema_version"] = json!(42),
                "field" => original["extension"] = json!(true),
                "missing" if std::ptr::eq(store, &snapshot) => continue,
                "receipt" => {
                    let key = json!(["r", "slot", "sink"]).to_string();
                    store.compare_exchange("delivery:example",&key,None,json!({"request":{"idempotency_key":key,"recipient":"private","content":null},"outcome":null}))?;
                }
                _ => {}
            }
            let rev = store.compare_exchange(scope, "r", None, original.clone())?;
            if case == "revision" && std::ptr::eq(store, &active) {
                store.compare_exchange(scope, "r", Some(rev), original)?;
            }
        }
        assert!(verify_backup(&active, &active, app, &manifest).is_err());
        let before = active.load(scope, "r")?.unwrap();
        let port = port_execution(&active, &snapshot, app, &manifest, 32);
        let after = active.load(scope, "r")?.unwrap();
        if case == "valid" {
            assert_eq!(port?.written, 1);
            assert_eq!(after.value["reconciliations"], json!([]));
            assert_eq!(snapshot.load(scope, "r")?.unwrap().value, row);
            assert_eq!(
                verify_backup(&active, &snapshot, app, &manifest)?.remaining,
                0
            );
        } else {
            assert!(port.is_err(), "{case}");
            assert_eq!(before.value, after.value);
            assert_eq!(before.revision, after.revision);
        }
    }
    Ok(())
}
