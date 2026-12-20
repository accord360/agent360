use agent360_core::{Result, catalog::*};
use agent360_storage::PostgresStore;
use serde_json::json;

fn open() -> Result<PostgresStore> {
    PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())
}
#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn reconcile_concurrently_publish_and_reopen() -> Result<()> {
    let app = agent360_core::telemetry::TraceContext::fresh().trace_id;
    let scope = Workspace::default().scope(&app)?;
    let other = Workspace {
        environment: "other".into(),
        ..Default::default()
    }
    .scope(&app)?;
    let key = "prompt/agent";
    let template = |value: &str| Descriptor {
        kind: "prompt".into(),
        id: "agent".into(),
        config: json!({"text":value}),
        schema: json!({"type":"string"}),
        references: vec![],
    };
    let manifest = |value: &str| Manifest::from([(key.into(), template(value))]);
    std::thread::scope(|threads| -> Result<()> {
        let workers: Vec<_> = (0..4)
            .map(|_| threads.spawn(|| open()?.reconcile(&scope, "one", &manifest("initial"))))
            .collect();
        for worker in workers {
            assert_eq!(worker.join().unwrap()?.generation, 1);
        }
        Ok(())
    })?;
    let db = open()?;
    assert_eq!(db.history(&scope, key)?.len(), 1);
    assert_eq!(db.snapshot(&other, None)?, None);
    let draft = Draft {
        id: "d".into(),
        base: 1,
        key: key.into(),
        config: json!({"text":"BA"}),
        actor: "author".into(),
    };
    db.save_draft(&scope, &draft)?;
    assert!(db.draft(&other, "d").is_err());
    assert_eq!(db.publish(&scope, &draft, "reviewer")?.generation, 2);
    assert!(db.publish(&scope, &draft, "reviewer").is_err());
    drop(db);
    let db = open()?;
    assert_eq!(
        db.snapshot(&scope, Some(1))?.unwrap().components,
        manifest("initial")
    );
    assert_eq!(
        db.reconcile(&scope, "two", &manifest("candidate"))?
            .components,
        manifest("BA")
    );
    db.reconcile(&scope, "two", &manifest("candidate"))?;
    assert_eq!(db.history(&scope, key)?.len(), 3);
    let mut incompatible = manifest("broken");
    incompatible.get_mut(key).unwrap().schema = json!({});
    assert!(db.reconcile(&scope, "bad", &incompatible).is_err());
    assert_eq!(db.snapshot(&scope, None)?.unwrap().release, "two");
    db.reconcile(&scope, "three", &Manifest::new())?;
    assert!(db.reconcile(&scope, "four", &manifest("initial")).is_err());
    assert_eq!(db.history(&scope, key)?.len(), 3);
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn stale_second_draft_rolls_back_first_revision() -> Result<()> {
    let db = open()?;
    let scope =
        Workspace::default().scope(&agent360_core::telemetry::TraceContext::fresh().trace_id)?;
    let manifest: Manifest = ["a", "b"]
        .into_iter()
        .map(|id| {
            let d = Descriptor {
                kind: "prompt".into(),
                id: id.into(),
                config: json!({"text":"old"}),
                schema: json!({}),
                references: vec![],
            };
            (d.key(), d)
        })
        .collect();
    db.reconcile(&scope, "release", &manifest)?;
    let save = |id: &str, base, key: &str| -> Result<Draft> {
        let d = Draft {
            id: id.into(),
            base,
            key: key.into(),
            config: json!({"text":id}),
            actor: "writer".into(),
        };
        db.save_draft(&scope, &d)?;
        Ok(d)
    };
    let stale = save("stale", 1, "prompt/b")?;
    db.publish(&scope, &save("next", 1, "prompt/b")?, "editor")?;
    let first = save("first", 2, "prompt/a")?;
    assert!(db.publish_many(&scope, &[first, stale], "editor").is_err());
    assert_eq!(db.history(&scope, "prompt/a")?.len(), 1);
    let now = db.snapshot(&scope, None)?.unwrap();
    assert_eq!(now.generation, 2);
    assert_eq!(now.components["prompt/a"].config["text"], "old");
    Ok(())
}
