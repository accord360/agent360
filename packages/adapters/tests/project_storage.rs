use agent360_adapters::bootstrap::{
    Adapter, ApplicationDefinition, IdentityPolicy, StoragePlan, StorageRole::*, StorageServices,
    StoreBinding,
};
use agent360_application::{VerifiedCaller, Workspace, settings::SettingOverrides};
use agent360_core::{
    Error, Result, RunEvent, RunRecord, RunStatus, RunStore, SCHEMA_VERSION, StateStore,
    VersionedState,
};
use agent360_storage::MemoryRunStore;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

const PLAN: StoragePlan = StoragePlan {
    id: "primary",
    roles: &[
        (Runs, "primary"),
        (Conversations, "primary"),
        (Memory, "primary"),
        (Slack, "primary"),
    ],
    adapters: &[
        Adapter::Fixture,
        Adapter::Sqlite,
        Adapter::Supplied,
        Adapter::Postgres,
    ],
    require_durable: false,
    artifact_retention_seconds: 120,
    build: |b| b.construct(|| Ok(MemoryRunStore::default())),
};
fn fixture() -> StorageServices {
    StorageServices::shared(Arc::new(MemoryRunStore::default()), false)
}

#[test]
fn shared_and_distinct_roles_validate_before_admission() -> Result<()> {
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    let plan = StoragePlan {
        build: |b| {
            BUILDS.fetch_add(1, Ordering::SeqCst);
            b.construct(|| Ok(MemoryRunStore::default()))
        },
        ..PLAN
    };
    let schema = plan.schema()?;
    assert_eq!(schema["properties"]["roles"]["const"]["runs"], "primary");
    assert!(!schema.to_string().contains("password"));
    let vars: BTreeMap<String, String> = Default::default();
    let def = ApplicationDefinition::new("demo", |_, _| panic!("discovery activated"))
        .with_storage_plan(plan);
    def.run_with(
        vec!["discover-env".into()],
        &vars,
        SettingOverrides::default(),
    )?;
    let shared = fixture();
    let bindings = || BTreeMap::from([("primary", StoreBinding::Supplied(&shared))]);
    assert!(plan.activate(bindings(), true).is_err());
    assert_eq!(BUILDS.load(Ordering::SeqCst), 1);
    let bound = plan.activate(bindings(), false)?;
    assert!(Arc::ptr_eq(&bound.run_store, &shared.run_store));
    assert!(Arc::ptr_eq(
        bound.memory_store.as_ref().unwrap(),
        bound.conversation_store.as_ref().unwrap()
    ));
    assert_eq!(BUILDS.load(Ordering::SeqCst), 2);
    let split = StoragePlan {
        roles: &[
            (Runs, "primary"),
            (Conversations, "primary"),
            (Memory, "facts"),
        ],
        ..plan
    };
    assert!(split.activate(bindings(), false).is_err());
    assert_eq!(BUILDS.load(Ordering::SeqCst), 2);
    let facts = fixture();
    let mut map = bindings();
    map.insert("facts", StoreBinding::Supplied(&facts));
    let bound = split.activate(map, false)?;
    assert_eq!(BUILDS.load(Ordering::SeqCst), 4);
    assert!(bound.slack_store.is_none());
    let memory = bound.memory_store.unwrap();
    assert!(Arc::ptr_eq(&memory, facts.memory_store.as_ref().unwrap()));
    memory.compare_exchange("facts", "id", None, json!("memory"))?;
    assert!(
        bound
            .conversation_store
            .unwrap()
            .load("facts", "id")?
            .is_none()
    );
    let mut bad = fixture();
    bad.memory_store = None;
    assert!(
        PLAN.activate(
            BTreeMap::from([("primary", StoreBinding::Supplied(&bad))]),
            false
        )
        .is_err()
    );
    bad = fixture();
    bad.durable = true;
    assert!(
        PLAN.activate(
            BTreeMap::from([("primary", StoreBinding::Supplied(&bad))]),
            true
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn shared_sqlite_scopes_every_role_across_restarts() -> Result<()> {
    scoped_restart(None)
}
#[test]
#[ignore = "requires a fresh disposable PostgreSQL database"]
fn shared_postgres_scopes_roles_and_catalog_across_restarts() -> Result<()> {
    let host = std::env::var("AGENT360_TEST_PG_HOST").unwrap();
    let password = std::env::var("AGENT360_TEST_PG_PASSWORD").unwrap();
    scoped_restart(Some((&host, &password)))
}
fn scoped_restart(pg: Option<(&str, &str)>) -> Result<()> {
    let path = std::env::temp_dir().join(format!("scoped-workspace-{}.db", std::process::id()));
    let scopes = [
        ("local", "gtm", "development", "demo"),
        ("local", "coding", "development", "demo"),
        ("local", "gtm", "staging", "demo"),
        ("tenant", "gtm", "development", "demo"),
        ("local", "gtm", "development", "other"),
    ];
    for reopen in [false, true] {
        let services = PLAN.activate(
            BTreeMap::from([(
                "primary",
                match pg {
                    Some((host, password)) => StoreBinding::Postgres {
                        host,
                        database: "agent360",
                        user: "agent360",
                        password,
                    },
                    None => StoreBinding::Sqlite(&path),
                },
            )]),
            true,
        )?;
        for (i, (tenant, project, environment, application)) in scopes.iter().copied().enumerate() {
            let workspace = Workspace {
                tenant: tenant.into(),
                project: project.into(),
                environment: environment.into(),
            };
            let scoped = services.clone().in_workspace(&workspace, application)?;
            let runs = scoped.run_store;
            let state = runs.state_store().unwrap();
            let catalog = state.catalog();
            assert_eq!(catalog.is_some(), pg.is_some());
            let scope = workspace.scope(application)?;
            if let Some(catalog) = catalog {
                assert!(catalog.snapshot("sibling", None).is_err());
            }
            let release = format!("release-{i}");
            if !reopen {
                if let Some(catalog) = catalog {
                    catalog.reconcile(&scope, &release, &Default::default())?;
                }
                runs.create(RunRecord {
                    release_pin: None,
                    schema_version: SCHEMA_VERSION,
                    id: "same".into(),
                    input: release.clone(),
                    output: None,
                    error: None,
                    status: RunStatus::Queued,
                    events: vec![RunEvent {
                        sequence: 1,
                        status: RunStatus::Queued,
                    }],
                })?;
            }
            if let Some(catalog) = catalog {
                assert_eq!(catalog.snapshot(&scope, None)?.unwrap().release, release);
            }
            let run = runs.get("same")?;
            assert_eq!(run.id, "same");
            assert_eq!(run.input, release);
            for (role, store) in [
                ("patch", state),
                ("test", state),
                ("memory", scoped.memory_store.as_deref().unwrap()),
                ("thread", scoped.conversation_store.as_deref().unwrap()),
                ("receipts", scoped.slack_store.as_deref().unwrap()),
            ] {
                if !reopen {
                    store.compare_exchange(role, "same", None, json!([role, i]))?;
                }
                assert_eq!(store.load(role, "same")?.unwrap().value, json!([role, i]));
                assert_eq!(store.list(role)?.len(), 1);
            }
        }
        assert!(services.run_store.get("same").is_err());
        assert!(services.slack_store.unwrap().list("receipts")?.is_empty());
    }
    if pg.is_none() {
        std::fs::remove_file(path).unwrap();
    }
    Ok(())
}

static CLOSES: AtomicUsize = AtomicUsize::new(0);
struct Probe;
impl Drop for Probe {
    fn drop(&mut self) {
        CLOSES.fetch_add(1, Ordering::SeqCst);
    }
}
impl RunStore for Probe {
    fn state_store(&self) -> Option<&dyn StateStore> {
        Some(self)
    }
    fn create(&self, _: RunRecord) -> Result<()> {
        panic!("partial admission")
    }
    fn save(&self, _: u64, _: RunRecord) -> Result<()> {
        panic!("partial admission")
    }
    fn get(&self, _: &str) -> Result<RunRecord> {
        panic!("partial admission")
    }
}
impl StateStore for Probe {
    fn load(&self, _: &str, _: &str) -> Result<Option<VersionedState>> {
        panic!("partial admission")
    }
    fn compare_exchange(&self, _: &str, _: &str, _: Option<u64>, _: Value) -> Result<u64> {
        panic!("partial admission")
    }
}

#[test]
fn failure_releases_only_acquired_handles_and_redacts_adapter_errors() -> Result<()> {
    let plan = StoragePlan {
        build: |b| match b {
            StoreBinding::Fixture => Ok(StorageServices::shared(Arc::new(Probe), false)),
            StoreBinding::Supplied(s) => Ok(s.clone()),
            _ => Err(Error("sensitive-adapter-detail".into())),
        },
        ..PLAN
    };
    let split = StoragePlan {
        roles: &[(Runs, "primary"), (Memory, "secondary")],
        ..plan
    };
    let error = split
        .activate(
            BTreeMap::from([
                ("primary", StoreBinding::Fixture),
                ("secondary", StoreBinding::Sqlite("sensitive-path".as_ref())),
            ]),
            false,
        )
        .err()
        .unwrap();
    assert!(!error.to_string().contains("sensitive"));
    assert_eq!(CLOSES.load(Ordering::SeqCst), 1);
    let launch = || {
        ApplicationDefinition::new("demo", |_, _| Err(Error("downstream failure".into())))
            .with_storage_plan(plan)
            .with_environment_prefix("TEST_")
            .with_identity(
                IdentityPolicy::new().with_local_caller(VerifiedCaller::new("caller").unwrap()),
            )
    };
    let run = |d: ApplicationDefinition, vars: BTreeMap<String, String>| {
        d.run_with(
            vec!["start-cli".into(), "help".into()],
            &vars,
            SettingOverrides::default(),
        )
    };
    let err = run(
        launch(),
        BTreeMap::from([
            ("TEST_DB".into(), "unreachable".into()),
            ("TEST_POSTGRES_HOST".into(), "localhost".into()),
        ]),
    )
    .unwrap_err();
    assert!(err.to_string().contains("choose either"));
    assert_eq!(CLOSES.load(Ordering::SeqCst), 1);
    assert!(
        run(launch(), BTreeMap::new())
            .unwrap_err()
            .to_string()
            .contains("downstream failure")
    );
    assert_eq!(CLOSES.load(Ordering::SeqCst), 2);
    let borrowed = StorageServices::shared(Arc::new(Probe), false);
    assert!(
        run(
            launch().with_storage(borrowed.clone()),
            BTreeMap::from([("TEST_DB".into(), "unused".into())])
        )
        .unwrap_err()
        .to_string()
        .contains("conflicts")
    );
    assert!(run(launch().with_storage(borrowed.clone()), BTreeMap::new()).is_err());
    assert_eq!(CLOSES.load(Ordering::SeqCst), 2);
    drop(borrowed);
    assert_eq!(CLOSES.load(Ordering::SeqCst), 3);
    Ok(())
}
