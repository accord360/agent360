use agent360_core::{
    Result,
    catalog::{git::*, *},
};
use agent360_storage::PostgresStore;
use serde_json::json;
use std::collections::BTreeMap;

fn sample(id: &str, old: bool) -> Candidate {
    let build = Build {
        application: "demo".into(),
        repository: "team/repo".into(),
        root: ".".into(),
        commit: id.repeat(40),
        artifact: id.repeat(64),
    };
    let mut components = Manifest::new();
    let mut sources = BTreeMap::new();
    for (kind, name) in [
        ("application", "demo"),
        ("skill", "shared"),
        ("prompt", "private"),
    ] {
        if !old && kind == "prompt" {
            continue;
        }
        let d = Descriptor {
            kind: kind.into(),
            id: name.into(),
            config: json!({}),
            schema: json!({"class":"definition","version":1,"read_only":"compiled"}),
            references: if kind == "application" {
                vec!["skill/shared".into()]
            } else {
                vec![]
            },
        };
        sources.insert(d.key(), vec![]);
        components.insert(d.key(), d);
    }
    Candidate {
        build,
        components,
        membership: Membership {
            version: 1,
            source_index: "e".repeat(64),
            sources,
        },
    }
}
#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn git_import_is_atomic_immutable_and_rebuildable() -> Result<()> {
    let conn = std::env::var("AGENT360_TEST_POSTGRES").unwrap();
    let mut sql = postgres::Client::connect(&conn, postgres::NoTls).unwrap();
    let open = || PostgresStore::connect_local(&conn);
    let db = open()?;
    let w = Workspace {
        project: agent360_core::telemetry::TraceContext::fresh().trace_id,
        ..Default::default()
    };
    let scope = w.scope("demo")?;
    let first = sample("a", true);
    let a = first.reference()?;
    let ns = a.build.namespace(&scope)?;
    let second = sample("b", false);
    let b = second.reference()?;
    let mut invalid = first.clone();
    invalid.membership.version = 99;
    assert!(invalid.reference().is_err());
    invalid = first.clone();
    invalid.components.remove("skill/shared");
    invalid.membership.sources.remove("skill/shared");
    assert!(invalid.reference().is_err());
    let initial = first.clone().verify(&a)?;
    db.index_git(&scope, &initial)?;
    open()?.index_git(&scope, &initial)?;
    assert!(db.snapshot(&scope, None)?.is_none());
    assert!(db.reconcile(&ns, "foreign", &first.components).is_err());
    let mut conflict = first.clone();
    conflict.build.commit = "3".repeat(40);
    let c = conflict.reference()?;
    assert!(conflict.clone().verify(&a).is_err());
    assert!(db.index_git(&scope, &conflict.verify(&c)?).is_err());
    let mut blocked = second.clone();
    blocked.components.get_mut("skill/shared").unwrap().config = json!({"attempt":1});
    let bad = blocked.reference()?;
    // Fail on final membership insert after the versions and snapshot have been staged.
    let constraint = format!("test_{}", w.project);
    sql.batch_execute(&format!("ALTER TABLE agent360_git_builds ADD CONSTRAINT {constraint} CHECK (manifest <> '{}') NOT VALID",bad.manifest)).unwrap();
    assert!(db.index_git(&scope, &blocked.verify(&bad)?).is_err());
    sql.batch_execute(&format!(
        "ALTER TABLE agent360_git_builds DROP CONSTRAINT {constraint}"
    ))
    .unwrap();
    assert!(db.read_git(&scope, &bad).is_err());
    assert_eq!(db.history(&ns, "skill/shared")?.len(), 1);
    assert_eq!(db.read_git(&scope, &a)?.candidate().reference()?, a);
    let next = second.verify(&b)?;
    db.index_git(&scope, &next)?;
    assert_eq!(db.history(&ns, "skill/shared")?.len(), 1);
    assert_eq!(search(&db, &w, &b, "", |_| true)?.entries.len(), 2);
    assert_eq!(search(&db, &w, &a, "", |_| true)?.entries.len(), 3);
    let restricted = search(&db, &w, &a, "", |grant| match grant {
        Read::Release(..) => true,
        Read::Component(k) => k == "application/demo",
        _ => false,
    })?;
    assert_eq!(restricted.totals["definition"], 1);
    let visible = serde_json::to_string(&restricted).unwrap();
    assert!(
        !visible.contains("shared") && !visible.contains("private") && !visible.contains("files")
    );
    assert!(search(&db, &w, &a, "", |_| false).is_err());
    let other = Workspace {
        environment: "production".into(),
        ..w.clone()
    }
    .scope("demo")?;
    assert!(db.read_git(&other, &a).is_err());
    db.index_git(&other, &initial)?;
    assert!(db.read_git(&other, &b).is_err());
    sql.execute(
        "DELETE FROM agent360_component_edges WHERE scope=$1",
        &[&ns],
    )
    .unwrap();
    assert!(db.read_git(&scope, &a).is_err());
    assert!(db.read_git(&scope, &b).is_err());
    assert_eq!(open()?.read_git(&other, &a)?.candidate().reference()?, a);
    db.reindex_git(&scope, &initial)?;
    assert_eq!(db.read_git(&scope, &a)?.candidate().reference()?, a);
    assert!(db.read_git(&scope, &b).is_err());
    db.reindex_git(&scope, &next)?;
    assert_eq!(db.read_git(&scope, &b)?.candidate().reference()?, b);
    let legacy = db.reconcile(&scope, "unlinked", &first.components)?;
    let base = db.legacy_catalog(&scope)?;
    let key = serde_json::json!([w.tenant, "demo", scope]).to_string();
    db.cutover(Cutover {
        scope: &scope,
        baseline: &base,
        ledger_key: &key,
        expected: None,
        ledger: json!({"authority":"fixture"}),
    })?;
    assert!(!db.legacy_drift(&scope)?);
    // Simulate a conflicting direct write with Git unavailable.
    sql.execute("UPDATE agent360_component_versions SET descriptor=jsonb_set(descriptor,'{config}','{\"other\":true}'::jsonb) WHERE scope=$1",&[&scope]).unwrap();
    assert!(open()?.legacy_drift(&scope)?);
    assert_ne!(db.snapshot(&scope, None)?, Some(legacy));
    assert_eq!(db.read_git(&scope, &a)?.candidate().reference()?, a);
    assert!(sql.execute("INSERT INTO agent360_config_snapshots(scope,generation,release,revisions) VALUES($1,2,'old','{}')",&[&scope]).is_err());
    // Drop only this fixture's derived rows. Independent operational records
    // have their own recovery boundary and cannot be reconstructed from the artifact.
    use agent360_core::StateStore;
    let operational = ["run", "approval", "grants", "draft", "audit", "activation"];
    for k in operational {
        db.compare_exchange(&scope, k, None, json!({"record":k}))?;
    }
    let mut tx = sql.transaction().unwrap();
    for table in [
        "git_builds",
        "config_snapshots",
        "component_edges",
        "component_versions",
        "components",
    ] {
        tx.execute(
            &format!("DELETE FROM agent360_{table} WHERE scope=$1"),
            &[&ns],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    assert!(db.read_git(&scope, &a).is_err());
    db.index_git(&scope, &initial)?;
    assert_eq!(db.read_git(&scope, &a)?.candidate().reference()?, a);
    assert_eq!(search(&db, &w, &a, "", |_| true)?.entries.len(), 3);
    for k in operational {
        let state = db.load(&scope, k)?.unwrap();
        assert_eq!(state.value, json!({"record":k}));
        assert!(db.load(&other, k)?.is_none());
        // Separate authorized restore into the recovery environment.
        db.compare_exchange(&other, k, None, state.value.clone())?;
        assert_eq!(db.load(&other, k)?.unwrap().value, state.value);
    }
    Ok(())
}
