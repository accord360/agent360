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
fn projects_and_sources_preserve_host_grants() {
    let root = std::env::temp_dir().join(format!("cli-inventory-{}", std::process::id()));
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

    let out = cli(&["show", "--project", "gtm-agents"]);
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
        serde_json::json!(restricted.projects[0])
    );
    let command = Command::new(env!("CARGO_BIN_EXE_agent360"))
        .args(["sources", "invalid"])
        .output()
        .unwrap();
    assert!(!command.status.success());
    fs::remove_dir_all(root).unwrap();
}
