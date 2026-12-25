use agent360_sdk::workspace::{Inventory, ProjectBinding};
use std::{fs, path::Path, process::Command};
fn fixture(root: &Path, id: &str) -> ProjectBinding {
    let relative = format!("apps/{id}");
    let dir = root.join(&relative);
    fs::create_dir_all(dir.join("src/agent360_src")).unwrap();
    fs::write(
        dir.join("src/agent360_src/project.rs"),
        "compile_error!(\"discovery never compiles code\");",
    )
    .unwrap();
    let application = format!("{id}-demo");
    fs::write(dir.join("studio.bindings.json"),serde_json::json!({"version":2,"project":application,"components":{format!("application/{application}"):["src/agent360_src/project.rs"]}}).to_string()).unwrap();
    ProjectBinding {
        id: id.into(),
        application,
        root: relative,
    }
}
#[test]
fn discovery_is_authorized_explicit_and_drift_sensitive() {
    let root = std::env::temp_dir().join(format!("workspace-inventory-{}", std::process::id()));
    let grants = [
        fixture(&root, "gtm-agents"),
        fixture(&root, "coding-agents"),
    ];
    let path = root.join("agent360.workspace.toml");
    let entry = |p: &ProjectBinding| {
        format!(
            "[[projects]]\nid={:?}\nroot={:?}\napplication={:?}\n",
            p.id, p.root, p.application
        )
    };
    let raw = format!("version=1\n{}{}", entry(&grants[0]), entry(&grants[1]));
    fs::write(&path, &raw).unwrap();
    let load = || Inventory::load(&root, &grants);
    let inv = load().unwrap();
    assert!(inv.select(None).is_err());
    let selected = inv.select(Some("coding-agents")).unwrap();
    assert_ne!(
        selected.binding.id,
        inv.select(Some("gtm-agents")).unwrap().binding.id
    );
    let restricted = Inventory::load(&root, &grants[..1]).unwrap();
    assert!(restricted.select(None).is_err());
    assert!(restricted.select(Some("coding-agents")).is_err());
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_agent360"))
            .arg("projects")
            .args(args)
            .env("AGENT360_WORKSPACE_ROOT", &root)
            .env(
                "AGENT360_PROJECT_BINDINGS",
                serde_json::to_string(&grants[..1]).unwrap(),
            )
            .output()
            .unwrap()
    };
    let out = cli(&["list"]);
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
        serde_json::json!(restricted.projects)
    );
    let denied = cli(&["show", "--project", "coding-agents"]);
    assert!(
        !denied.status.success()
            && denied.stdout.is_empty()
            && !String::from_utf8_lossy(&denied.stderr).contains("coding")
    );
    fs::write(&path, format!("{raw}# revision\n")).unwrap();
    assert_ne!(
        load()
            .unwrap()
            .select(Some("coding-agents"))
            .unwrap()
            .revision,
        selected.revision
    );
    for invalid in [
        raw.replace("apps/coding-agents", "apps/gtm-agents/sub"),
        raw.replace("apps/coding-agents", "../escape"),
        raw.replace("id=\"coding-agents\"", "id=\"gtm-agents\""),
        raw.replace("version=1", "version=2"),
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(Inventory::load(&root, &grants[..1]).is_err());
    }
    fs::write(&path, raw).unwrap();
    fs::copy(
        root.join("apps/gtm-agents/studio.bindings.json"),
        root.join("apps/coding-agents/studio.bindings.json"),
    )
    .unwrap();
    assert!(load().is_err());
    assert!(Inventory::load(&root, &grants[..1]).is_ok());
    fs::remove_dir_all(root).unwrap();
}

// Both applications own "primary". Build each typed declaration and let the
// generated maps, CLI and deployment resolver agree on the selected target.
#[test]
fn compiled_roots_select_their_own_primary_and_consumer() -> agent360_sdk::Result<()> {
    use agent360_sdk::releases::Artifact;
    use agent360_sdk::workspace::deployment::{DeploymentBinding, StorageTarget};
    use agent360_sdk::{
        Adapter, SqliteStore, StoragePlan, StorageRole, StorageServices, StoreBinding, Workspace,
        prelude::*,
    };
    use std::{collections::BTreeMap, sync::Arc};
    const ENTRY: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "project");
    const STORAGE: ProjectSource =
        ProjectSource::new("src/agent360_src/storage/primary.rs", "storage");
    let root = std::env::temp_dir().join(format!("typed-workspace-{}", std::process::id()));
    let mut grants = Vec::new();
    let mut projects = BTreeMap::new();
    let mut manifest = "version=1\n".to_owned();
    for id in ["gtm", "coding"] {
        let application = format!("{id}-demo");
        let dir = root.join(id);
        fs::create_dir_all(dir.join("src/agent360_src/storage")).unwrap();
        fs::write(dir.join("src/agent360_src/project.rs"), "project").unwrap();
        fs::write(dir.join("src/agent360_src/storage/primary.rs"), "storage").unwrap();
        let spec = ProjectStorage {
            id: "primary",
            capabilities: agent360_sdk::StorageCapabilities {
                conversations: false,
                memory: false,
            },
            offline: || panic!("inspection invoked factory"),
        };
        let plan = StoragePlan {
            id: "primary",
            roles: if id == "gtm" {
                &[
                    (StorageRole::Runs, "primary"),
                    (StorageRole::Slack, "primary"),
                ]
            } else {
                &[
                    (StorageRole::Runs, "primary"),
                    (StorageRole::Artifacts, "primary"),
                ]
            },
            adapters: &[Adapter::Supplied],
            require_durable: true,
            artifact_retention_seconds: 60,
            build: |b| b.construct(|| panic!("unexpected fallback")),
        };
        let consumer =
            ProjectResource::new("consumer", id, ENTRY, serde_json::json!({"type":"object"}))
                .requires("storage", "primary")
                .read_only("fixture");
        let project = Project::builder(&application, ENTRY)
            .registered_storage(spec, plan, STORAGE)
            .resource(consumer)
            .build()?;
        project.generate_sources(&dir)?;
        grants.push(ProjectBinding {
            application: application.clone(),
            root: id.into(),
            id: id.into(),
        });
        manifest += &format!("[[projects]]\nid='{id}'\nroot='{id}'\napplication='{application}'\n");
        projects.insert(id, project);
    }
    fs::write(root.join("agent360.workspace.toml"), manifest).unwrap();
    let selected = Inventory::load(&root, &grants)?;
    for restart in [false, true] {
        let sqlite = Arc::new(SqliteStore::open(root.join("shared.db"))?);
        let services = StorageServices::shared(sqlite.clone(), true);
        for id in ["gtm", "coding"] {
            let project = &projects[id];
            let target = selected.select(Some(id))?;
            let sources = project.check_sources(&root.join(id))?;
            target.verify(project.id(), &sources.digests)?;
            assert!(
                target
                    .verify(
                        if id == "gtm" {
                            "coding-demo"
                        } else {
                            "gtm-demo"
                        },
                        &sources.digests
                    )
                    .is_err()
            );
            let entries = project.inspect_sources(&sources)?.entries;
            assert!(
                entries[&format!("consumer/{id}")]
                    .dependencies
                    .contains("storage/primary")
            );
            let cli = Command::new(env!("CARGO_BIN_EXE_agent360"))
                .args(["projects", "show", "--project", id])
                .env("AGENT360_WORKSPACE_ROOT", &root)
                .env(
                    "AGENT360_PROJECT_BINDINGS",
                    serde_json::to_string(&grants).unwrap(),
                )
                .output()
                .unwrap();
            assert!(cli.status.success());
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&cli.stdout).unwrap(),
                serde_json::json!(target)
            );
            let workspace = Workspace {
                project: target.binding.id.clone(),
                ..Default::default()
            };
            let deployment = StorageTarget {
                workspace: &workspace,
                application: project.id(),
                authorize: &|_| true,
            };
            let plan = project.storage_plan().unwrap();
            assert!(deployment.stage(plan, BTreeMap::new()).is_err());
            let staged = deployment.stage(
                plan,
                BTreeMap::from([(
                    "primary",
                    DeploymentBinding {
                        generation: 1,
                        adapter: StoreBinding::Supplied(&services),
                    },
                )]),
            )?;
            if !restart {
                deployment.promote(
                    sqlite.as_ref(),
                    &staged,
                    Artifact {
                        digest: target.index_digest.clone(),
                        release: id.into(),
                        definitions: Default::default(),
                    },
                    None,
                    |_, _| true,
                )?;
            }
            let handles = deployment.resolve(sqlite.as_ref(), &staged, "same")?;
            let expected = if id == "coding" {
                serde_json::json!({"patch":"synthetic diff","tests":["passed"]})
            } else {
                serde_json::json!({"slack":"Sent"})
            };
            assert_eq!(handles.slack_store.is_some(), id == "gtm");
            assert_eq!(handles.artifacts.is_some(), id == "coding");
            let store = handles
                .artifacts
                .as_ref()
                .or(handles.slack_store.as_ref())
                .unwrap();
            if !restart {
                store.compare_exchange("fixture", "same", None, expected.clone())?;
            }
            assert_eq!(store.load("fixture", "same")?.unwrap().value, expected);
        }
    }
    fs::remove_dir_all(&root).unwrap();
    Ok(())
}
