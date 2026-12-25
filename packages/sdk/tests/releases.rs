use agent360_sdk::{MemoryRunStore, Result, releases::*, unix_time_ms};
struct Suite;
impl MigrationSuite for Suite {
    fn compiled(&self, op: &str, from: &str, to: &str) -> Option<Compatibility> {
        match (op, from, to) {
            ("old", "1", "2") => Some(Compatibility::Replaced("observe".into())),
            ("inspect", "1", "2") => Some(Compatibility::Verified),
            ("removed", "1", "2") => Some(Compatibility::Unsupported),
            _ => None,
        }
    }
}
#[test]
fn migration_and_scoped_rollback_restore() -> Result<()> {
    assert_eq!(
        check(&Suite, "old", "1", "2"),
        Compatibility::Replaced("observe".into())
    );
    assert_eq!(check(&Suite, "old", "1", "3"), Compatibility::Unknown);
    let db = MemoryRunStore::default();
    let remote = std::cell::Cell::new(true);
    let grant = |a| !matches!(a, Action::Promote) || remote.get();
    let e = Environment::open(&db, "a", "project", "dev", &grant)?;
    let artifact = |v: &str| Artifact {
        digest: v.repeat(64),
        release: v.into(),
        definitions: [("workflow".into(), v.into())].into(),
    };
    e.promote(None, artifact("1"), |_| true)?;
    e.promote(e.revision()?, artifact("2"), |_| true)?;
    assert_eq!(e.resolve("running")?.release, "2");
    e.promote(e.revision()?, artifact("1"), |_| true)?;
    remote.set(false);
    assert!(e.promote(e.revision()?, artifact("2"), |_| true).is_err());
    assert_eq!(e.resolve("running")?.release, "2");
    assert_eq!(e.resolve("new")?.release, "1");
    let snapshot = e.backup()?;
    let restore = Environment::open(&db, "a", "project", "restore", &|_| true)?;
    assert!(restore.restore(&snapshot, |_| false).is_err());
    restore.restore(&snapshot, |_| true)?;
    assert_eq!(restore.resolve("running")?.definitions["workflow"], "2");
    let foreign = Environment::open(&db, "b", "project", "restore", &|_| true)?;
    assert!(foreign.restore(&snapshot, |_| true).is_err());
    assert!(foreign.resolve("running").is_err());
    Ok(())
}
#[test]
fn disconnected_policy_cannot_restore_revoked_authority() -> Result<()> {
    let db = MemoryRunStore::default();
    let e = Environment::open(&db, "tenant", "app", "install", &|_| true)?;
    let mut p = Policy {
        tenant: "tenant".into(),
        installation: e.installation().into(),
        revision: 1,
        expires_ms: unix_time_ms() + 60000,
        roles: [("issuer.subject".into(), ["operator".into()].into())].into(),
    };
    assert!(e.install(p.clone(), |_| false).is_err());
    e.install(p.clone(), |_| true)?;
    e.authorize_subject("issuer.subject", "operator")?;
    let old = p.clone();
    p.revision = 2;
    p.roles.clear();
    e.install(p, |_| true)?;
    assert!(e.install(old, |_| true).is_err());
    assert!(e.authorize_subject("issuer.subject", "operator").is_err());
    let audit = e.audit()?;
    assert_eq!(audit.len(), 2);
    assert!(!audit[1].permitted);
    assert_eq!(audit[1].policy_revision, 2);
    Ok(())
}
