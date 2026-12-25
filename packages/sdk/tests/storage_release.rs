use agent360_sdk::{
    Adapter, Result, SqliteStore, StoragePlan, StorageRole, StorageServices, StoreBinding,
    Workspace, releases::Artifact, workspace::deployment::*,
};
use serde_json::json;
use std::{cell::Cell, collections::BTreeMap, sync::Arc};
const PLAN: StoragePlan = StoragePlan {
    id: "primary",
    roles: &[
        (StorageRole::Runs, "primary"),
        (StorageRole::Slack, "primary"),
    ],
    adapters: &[Adapter::Supplied],
    require_durable: true,
    artifact_retention_seconds: 300,
    build: |binding| binding.construct(|| panic!("volatile fallback")),
};
fn artifact(rev: &str) -> Artifact {
    Artifact {
        digest: rev.repeat(64),
        release: rev.into(),
        definitions: Default::default(),
    }
}

#[test]
fn projects_pin_bindings_on_migration_and_rollback() -> Result<()> {
    let path = std::env::temp_dir().join(format!("release-scope-{}.db", std::process::id()));
    let allowed = Cell::new(true);
    let authorize = |_| allowed.get();
    let workspace = |name: &str| Workspace {
        project: name.into(),
        ..Default::default()
    };
    let g = workspace("gtm");
    let c = workspace("coding");
    let gtm = StorageTarget {
        workspace: &g,
        application: "demo",
        authorize: &authorize,
    };
    let coding = StorageTarget {
        workspace: &c,
        ..gtm
    };
    let changed = StoragePlan {
        artifact_retention_seconds: 120,
        ..PLAN
    };
    for restart in [false, true] {
        let store = Arc::new(SqliteStore::open(&path)?);
        let db = store.as_ref();
        let services = StorageServices::shared(store.clone(), true);
        let bindings = || {
            BTreeMap::from([(
                "primary",
                DeploymentBinding {
                    generation: 1,
                    adapter: StoreBinding::Supplied(&services),
                },
            )])
        };
        let old = coding.stage(PLAN, bindings())?;
        let next = coding.stage(changed, bindings())?;
        let other = gtm.stage(PLAN, bindings())?;
        assert_eq!(next.artifact_retention_seconds(), 120);
        assert_ne!(old.receipt(), other.receipt());

        if !restart {
            gtm.promote(db, &other, artifact("1"), None, |_, _| true)?;
            coding.promote(db, &old, artifact("1"), None, |_, _| true)?;
            for (project, release, label) in [(&gtm, &other, "receipt"), (&coding, &old, "patch")] {
                let bound = project.resolve(db, release, "pending")?;
                bound.run_store.state_store().unwrap().compare_exchange(
                    "artifacts",
                    "same",
                    None,
                    json!(label),
                )?;
            }
            assert!(
                coding
                    .promote(db, &next, artifact("2"), None, |_, _| true)
                    .is_err()
            );
            assert!(coding.resolve(db, &next, "wrong").is_err());

            let review = || TransitionReview {
                previous: old.receipt(),
                next: next.receipt(),
                migration: "checked-2",
                recovery: "restore-1",
            };
            assert!(
                coding
                    .promote(db, &next, artifact("2"), Some(review()), |_, _| false)
                    .is_err()
            );
            coding.resolve(db, &old, "still-old")?;
            coding.promote(db, &next, artifact("2"), Some(review()), |_, _| true)?;
            coding.resolve(db, &next, "new")?;
        }
        assert!(coding.resolve(db, &next, "pending").is_err());
        assert!(gtm.resolve(db, &next, "pending").is_err());
        for (project, release, label) in [(&gtm, &other, "receipt"), (&coding, &old, "patch")] {
            let bound = project.resolve(db, release, "pending")?;
            assert_eq!(
                bound
                    .run_store
                    .state_store()
                    .unwrap()
                    .load("artifacts", "same")?
                    .unwrap()
                    .value,
                json!(label)
            );
        }
        allowed.set(false);
        assert!(coding.resolve(db, &old, "pending").is_err());
        allowed.set(true);
        if restart {
            assert!(
                coding
                    .promote(db, &old, artifact("1"), None, |_, _| true)
                    .is_err()
            );
            coding.promote(
                db,
                &old,
                artifact("1"),
                Some(TransitionReview {
                    previous: next.receipt(),
                    next: old.receipt(),
                    migration: "rollback-1",
                    recovery: "restore-2",
                }),
                |_, _| true,
            )?;
            coding.resolve(db, &next, "new")?;
            coding.resolve(db, &old, "after-rollback")?;
        }
    }
    std::fs::remove_file(path).unwrap();
    Ok(())
}
