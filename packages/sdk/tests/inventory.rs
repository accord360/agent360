use agent360_sdk::{
    inventory::{Browse, GrantOrigin, Inventory, UsageEvidence},
    *,
};
use serde_json::json;
use std::collections::BTreeSet;
const SOURCE: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "fixture");
fn exercise(store: &dyn StateStore) -> Result<()> {
    let project = Project::builder("fixture", SOURCE)
        .function(Function::new("twice", "Double", |v: u32| Ok(v * 2)), SOURCE)
        .function(Function::new("other", "Identity", |v: u32| Ok(v)), SOURCE)
        .build()?;
    let host = project.host()?;
    let app = host.application();
    let mut inv = app.composition_inventory()?;
    let target = inv.reference("function/twice")?;
    let owner = inv.reference("function/other")?;
    for role in [UseRole::Tool, UseRole::Step, UseRole::Step] {
        inv.uses.push(UseRef {
            target: target.clone(),
            owner: owner.clone(),
            placement: format!("use{}", inv.uses.len()),
            role,
            revision: "v1".into(),
        });
    }
    let snapshot = inv.retain(store, "tenant1")?;
    let mut event = UsageEvidence {
        call: Occurrence {
            root: "root".into(),
            parent: "parent".into(),
            invocation: "1".into(),
            attempt: 1,
            binding: inv.uses[0].clone(),
            release: inv.release.clone(),
        },
        subject_ref: "principal-1".into(),
        origin: GrantOrigin::Personal,
        connection_ref: "slot-1".into(),
        method: None,
    };
    inv.record(store, "tenant1", &event)?;
    event.call.attempt = 2;
    inv.record(store, "tenant1", &event)?;
    inv.record(store, "tenant1", &event)?;
    event.call.invocation = "2".into();
    event.call.attempt = 1;
    event.origin = GrantOrigin::Shared;
    event.connection_ref = "slot-2".into();
    event.method = Some("delegated".into());
    inv.record(store, "tenant1", &event)?;
    let recovered = Inventory::restore(store, "tenant1", &snapshot)?;
    assert_eq!(recovered, inv);
    assert!(Inventory::restore(store, "tenant2", &snapshot).is_err());
    let events = recovered.occurrences(store, "tenant1", &inv.uses[0])?;
    assert_eq!(events.len(), 3);
    assert_eq!(events[2], event);
    assert_eq!(events[0].call.effect_key()?, events[1].call.effect_key()?);
    assert_eq!(events[0].subject_ref, events[2].subject_ref);
    let allowed = BTreeSet::from([target.key.clone()]);
    let mut q = Browse {
        limit: Some(1),
        ..Default::default()
    };
    let full = app.browse_registry(DiscoveryScope::All, false, &q)?;
    assert_eq!(full["items"].as_array().unwrap().len(), 1);
    assert!(!full.to_string().contains("src/"));
    let restricted = app.browse_registry(DiscoveryScope::Only(&allowed), false, &q)?;
    assert!(restricted.get("next").is_none());
    q.cursor = Some(full["next"].as_str().unwrap().into());
    assert!(
        app.browse_registry(DiscoveryScope::Only(&allowed), false, &q)
            .is_err()
    );
    let second = app.browse_registry(DiscoveryScope::All, false, &q)?;
    assert_ne!(full["items"], second["items"]);
    q.cursor = None;
    q.key = Some(owner.key);
    assert!(
        app.browse_registry(DiscoveryScope::Only(&allowed), false, &q)
            .is_err()
    );
    Ok(())
}
#[test]
fn sqlite_inventory() -> Result<()> {
    exercise(&SqliteStore::open(":memory:")?)
}
#[test]
#[ignore = "requires isolated PostgreSQL"]
fn postgres_inventory() -> Result<()> {
    exercise(&PostgresStore::connect_local(
        &std::env::var("AGENT360_COMPOSITION_TEST_URL").unwrap(),
    )?)
}
#[test]
fn empty_and_legacy_discovery() -> Result<()> {
    let project = Project::builder("empty", SOURCE).build()?;
    let app = project.host()?;
    assert!(
        app.application()
            .composition_inventory()?
            .definitions
            .keys()
            .all(|k| !k.starts_with("function/"))
    );
    assert_eq!(
        json!(
            app.application().browse_registry(
                DiscoveryScope::Only(&BTreeSet::new()),
                false,
                &Browse::default()
            )?["items"]
        ),
        json!([])
    );
    Ok(())
}
