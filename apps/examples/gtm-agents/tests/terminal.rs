use std::process::Command;
fn terminal_progress_uses_stderr_and_keeps_the_answer_on_stdout() {
    let result = fixture()
        .args([
            "start-cli",
            "agent",
            "gtm",
            "Qualify Acme: 30 seats and USD 1200 monthly budget.",
        ])
        .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "fixture")
        .env_remove("AGENT360_EXAMPLE_POSTGRES_HOST")
        .env_remove("AGENT360_EXAMPLE_DB")
        .output()
        .unwrap();
    assert!(result.status.success());
    let answer = String::from_utf8(result.stdout).unwrap();
    let status = String::from_utf8(result.stderr).unwrap();
    assert!(answer.contains("750"));
    assert!(!answer.contains("Working on your request"));
    assert!(!answer.contains("Using "));
    assert!(status.contains("Working on your request"));
    assert!(status.contains("Using "));
    assert!(status.contains("Preparing your response"));
    assert!(status.contains("Completed."));
    assert!(!status.contains("\x1b[")); // Redirected stderr is plain text.
}

fn terminal_lists_invokes_dispatches_and_reopens_recorded_runs() {
    let path =
        std::env::temp_dir().join(format!("gtm-agents-terminal-{}.sqlite", std::process::id()));
    let invoke = |args: &[&str]| {
        let result = fixture()
            .args(args)
            .env("AGENT360_EXAMPLE_DB", &path)
            .env("AGENT360_STUDIO_LINKED", "1")
            .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "fixture")
            .env_remove("AGENT360_EXAMPLE_POSTGRES_HOST")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    };
    assert!(invoke(&["start-cli", "help"]).contains("inspect <run-id>"));
    assert_eq!(invoke(&["start-cli", "list", "agents"]), "gtm\nhr\n");
    assert!(
        invoke(&[
            "start-cli",
            "agent",
            "gtm",
            "Qualify Acme: 30 seats and USD 1200 monthly budget."
        ])
        .contains("750")
    );
    let run = invoke(&[
        "start-cli",
        "workflow",
        "gtm-flow",
        "terminal-1",
        "\"Qualify Acme: 30 seats and USD 1200 monthly budget.\"",
    ]);
    assert!(run.contains("succeeded"));
    let saved = invoke(&["start-cli", "inspect", "terminal-1"]);
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["workflow"], "gtm-flow");
    assert!(saved["execution"]["graph"]["nodes"]["generate-response"]["targets"]["step-definition/generate-response"].is_string());
    assert_eq!(
        saved["context"]["release_pin"]["artifact"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    assert_eq!(saved["release"], "gtm-agents-demo-v5");
    let step = &saved["steps"]["main/1:generate-response"];
    assert_eq!(step["node"], "generate-response");
    let attempt = &step["attempt_history"][0];
    assert_eq!(attempt["step"], "main/1:generate-response");
    assert_eq!(
        attempt["input"],
        "Qualify Acme: 30 seats and USD 1200 monthly budget."
    );
    assert!(attempt["output"].as_str().unwrap().contains("750"));
    assert!(
        invoke(&[
            "start-cli",
            "message",
            "gtm",
            "terminal-event",
            "terminal-thread",
            "Qualify Acme: 30 seats and USD 1200 monthly budget."
        ])
        .contains("gtm-flow")
    );
    std::fs::remove_file(path).unwrap();
}

fn gemini_mode_preflights_credentials_and_lists_agents_without_model_calls() {
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_gtm-agents"));
        cmd.args(["start-cli", "list", "agents"])
            .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "gemini")
            .env_remove("AGENT360_EXAMPLE_MODEL")
            .env_remove("AGENT360_EXAMPLE_DB")
            .env_remove("AGENT360_EXAMPLE_POSTGRES_HOST");
        cmd
    };
    let missing = command().env_remove("GEMINI_API_KEY").output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("Export GEMINI_API_KEY"));
    for value in ["", "   "] {
        let blank = command()
            .env_remove("AGENT360_EXAMPLE_MODEL_PROVIDER")
            .env("GEMINI_API_KEY", value)
            .output()
            .unwrap();
        assert!(!blank.status.success());
        assert!(String::from_utf8_lossy(&blank.stderr).contains("GEMINI_API_KEY"));
    }
    let fixture = command()
        .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "fixture")
        .output()
        .unwrap();
    assert!(!fixture.status.success());
    assert!(String::from_utf8_lossy(&fixture.stderr).contains("cargo test -p agent360-gtm-agents"));
    let valid = command()
        .env_remove("AGENT360_EXAMPLE_MODEL_PROVIDER")
        .env("GEMINI_API_KEY", "offline-fixture-key")
        .output()
        .unwrap();
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );
    assert_eq!(String::from_utf8(valid.stdout).unwrap(), "gtm\nhr\n");
    assert!(!String::from_utf8_lossy(&valid.stderr).contains("offline-fixture-key"));
    let invalid = command()
        .env("GEMINI_API_KEY", "offline-fixture-key")
        .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "typo")
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(!String::from_utf8_lossy(&invalid.stderr).contains("offline-fixture-key"));
}

fn grouped_cli_json_and_legacy_commands_share_a_store() {
    let path = std::env::temp_dir().join(format!("gtm-groups-{}.sqlite", std::process::id()));
    let run = |args: &[&str]| {
        fixture()
            .env_clear()
            .env("AGENT360_EXAMPLE_MODEL_PROVIDER", "fixture")
            .env("AGENT360_EXAMPLE_DB", &path)
            .arg("start-cli")
            .args(args)
            .output()
            .unwrap()
    };
    let json = |args: &[&str]| -> serde_json::Value {
        let out = run(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    assert_eq!(
        json(&["agents", "list", "--json"])["agents"],
        serde_json::json!(["gtm", "hr"])
    );
    let text = "Qualify Acme: 12 seats and USD 600 monthly budget.";
    assert!(
        json(&["agents", "prompt", "gtm", text, "--json"])["content"]
            .as_str()
            .unwrap()
            .contains("300")
    );
    let first = json(&["agents", "chat", "gtm", text, "--json"]);
    assert!(first["content"]["text"].as_str().unwrap().contains("300"));
    assert!(first["content"]["a2ui"].is_array());
    let hr = run(&["agents", "chat", "hr", "Leave policy?"]);
    assert!(hr.status.success());
    assert_eq!(
        String::from_utf8_lossy(&hr.stdout)
            .matches("Offline HR: Leave policy?")
            .count(),
        1
    );
    let id = first["run_id"].as_str().unwrap();
    assert_eq!(
        json(&["runs", "inspect", id, "--json"]),
        json(&["inspect", id])
    );
    let repeat = json(&[
        "agents",
        "chat",
        "gtm",
        text,
        "--event",
        first["event_id"].as_str().unwrap(),
        "--thread",
        first["thread"].as_str().unwrap(),
        "--json",
    ]);
    assert_eq!(repeat["run_id"], id);
    assert_eq!(
        json(&["runs", "children", id, "0", "1", "--json"])["children"],
        serde_json::json!([])
    );
    let denied = run(&["runs", "inspect", "hidden-run", "--json"]);
    assert_eq!(denied.status.code(), Some(1));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&denied.stdout).unwrap(),
        serde_json::json!({"error":"denied"})
    );
    assert!(!String::from_utf8_lossy(&denied.stderr).contains("hidden-run"));
    assert!(run(&["runs", "--help"]).status.success());
    for args in [
        &["agents", "chat", "gtm", text, "--event", "orphan"][..],
        &["runs", "cancel"],
        &["workflows", "run", "bad"],
    ] {
        let out = run(args);
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage:"));
    }
    std::fs::remove_file(path).unwrap();
}

fn inspect_sources_exposes_contracts_without_runtime_data() {
    let run = Command::new(env!("CARGO_BIN_EXE_gtm-agents"))
        .arg("inspect-sources")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    let entries = &manifest["entries"];
    for (kind, count) in [
        ("agent", 2),
        ("workflow", 8),
        ("tool", 2),
        ("memory-policy", 2),
    ] {
        assert_eq!(
            entries
                .as_object()
                .unwrap()
                .iter()
                .filter(
                    |(key, d)| key.starts_with(&format!("{kind}/")) && d["section"] == "components"
                )
                .count(),
            count
        );
    }
    assert_eq!(entries["tool/plan_agent360_pilot"]["section"], "components");
    assert!(entries.get("workflow/qualify-lead").is_none());
    assert!(entries.get("function/assess-lead").is_none());
    assert_eq!(entries["prompt/gtm"]["section"], "settings");
    assert_eq!(entries["fixtures/models"]["section"], "system");
    assert_eq!(entries["trigger/user-message"]["section"], "system");
    for key in [
        "table/leads",
        "table/lead_qualifications",
        "workspace/lead-reports",
        "sandbox/report-builder",
    ] {
        let item = &entries[key];
        assert_eq!(item["version"], 1);
        assert_eq!(item["registered"], false);
        if key.starts_with("table/") {
            assert_eq!(item["writer"], "rust")
        } else {
            assert!(item["read_only"].is_string() && item["writer"].is_null());
        }
        assert!(item["schema"]["properties"].is_object());
    }
    assert_eq!(
        entries["sandbox/report-builder"]["dependencies"][0],
        "workspace/lead-reports"
    );
    assert_eq!(
        entries["table/lead_qualifications"]["dependencies"][0],
        "table/leads"
    );
    assert_eq!(
        entries["sandbox/report-builder"]["schema"]["properties"]["network"]["const"],
        false
    );
    assert!(entries["table/leads"]["schema"]["properties"]["id"].is_object());
}

fn monorepo_cli_checks_compiled_project_and_partitions_same_run_ids() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("gtm-projects-{}", std::process::id()));
    let shared = root.join("shared.db");
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = "version=1\n".to_string();
    let mut grants = Vec::new();
    // Two independently scoped instances of the same SDK build are a harder
    // isolation case than two binaries with distinct application names.
    for id in ["gtm", "coding"] {
        let dir = root.join(id);
        fs::create_dir_all(dir.join("src/agent360_src")).unwrap();
        for file in ["src/agent360_src/project.rs", "studio.bindings.json"] {
            fs::copy(project.join(file), dir.join(file)).unwrap();
        }
        manifest +=
            &format!("[[projects]]\nid='{id}'\nroot='{id}'\napplication='gtm-agents-demo'\n");
        grants.push(serde_json::json!({"id":id,"root":id,"application":"gtm-agents-demo"}));
    }
    fs::write(root.join("agent360.workspace.toml"), manifest).unwrap();
    let source = |args: &[&str]| {
        fixture()
            .env_clear()
            .current_dir(&root)
            .env("AGENT360_WORKSPACE_ROOT", &root)
            .env(
                "AGENT360_PROJECT_BINDINGS",
                serde_json::to_string(&grants).unwrap(),
            )
            .env("AGENT360_EXAMPLE_DB", &shared)
            .args(args)
            .output()
            .unwrap()
    };
    let list = source(&["projects", "list"]);
    assert!(list.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&list.stdout)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(
        source(&["projects", "show", "--project", "gtm"])
            .status
            .success()
    );
    assert!(
        source(&["--project", "gtm", "inspect-sources"])
            .status
            .success()
    );
    let before = fs::read(root.join("gtm/studio.bindings.json")).unwrap();
    for command in ["check-sources", "generate-sources"] {
        let result = source(&["--project", "gtm", command]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("checkout does not match"));
    }
    assert_eq!(
        before,
        fs::read(root.join("gtm/studio.bindings.json")).unwrap()
    );
    assert!(!shared.exists());
    let invoke = |id: Option<&str>, args: &[&str]| {
        let mut cmd = fixture();
        cmd.env_clear()
            .current_dir(&root)
            .env("AGENT360_WORKSPACE_ROOT", &root)
            .env(
                "AGENT360_PROJECT_BINDINGS",
                serde_json::to_string(&grants).unwrap(),
            )
            .env("AGENT360_EXAMPLE_DB", &shared);
        if let Some(project) = id {
            cmd.args(["--project", project]);
        }
        cmd.arg("start-cli").args(args).output().unwrap()
    };
    for selection in [None, Some("other")] {
        assert!(!invoke(selection, &["list", "agents"]).status.success());
        assert!(!shared.exists());
    }
    for id in ["gtm", "coding"] {
        let input = format!("\"{id} marker\"");
        let result = invoke(Some(id), &["workflow", "hr-flow", "same", &input]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    for id in ["coding", "gtm"] {
        let result = invoke(Some(id), &["inspect", "same"]);
        assert!(result.status.success());
        let record: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(record["input"], format!("{id} marker"));
    }
    fs::write(root.join("coding/src/agent360_src/project.rs"), "drift").unwrap();
    assert!(
        !invoke(Some("coding"), &["inspect", "same"])
            .status
            .success()
    );
    assert!(invoke(Some("gtm"), &["inspect", "same"]).status.success());
    fs::remove_dir_all(root).unwrap();
}

// The ordinary unit-test target runs component tests. Here we need only
// the same project constructor and its test model implementations.
#[allow(dead_code, unused_imports)]
mod agent360_src {
    include!(concat!(env!("OUT_DIR"), "/agent360_modules.rs"));
}
fn fixture() -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.arg("--fixture");
    cmd
}
fn main() -> agent360_sdk::Result<()> {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--fixture") {
        return agent360_src::project::project().run(agent360_sdk::build_inputs!(), args.collect());
    }
    let tests: &[(&str, fn())] = &[
        (
            "terminal_progress_uses_stderr_and_keeps_the_answer_on_stdout",
            terminal_progress_uses_stderr_and_keeps_the_answer_on_stdout,
        ),
        (
            "terminal_lists_invokes_dispatches_and_reopens_recorded_runs",
            terminal_lists_invokes_dispatches_and_reopens_recorded_runs,
        ),
        (
            "gemini_mode_preflights_credentials_and_lists_agents_without_model_calls",
            gemini_mode_preflights_credentials_and_lists_agents_without_model_calls,
        ),
        (
            "grouped_cli_json_and_legacy_commands_share_a_store",
            grouped_cli_json_and_legacy_commands_share_a_store,
        ),
        (
            "inspect_sources_exposes_contracts_without_runtime_data",
            inspect_sources_exposes_contracts_without_runtime_data,
        ),
        (
            "monorepo_cli_checks_compiled_project_and_partitions_same_run_ids",
            monorepo_cli_checks_compiled_project_and_partitions_same_run_ids,
        ),
    ];
    for (name, test) in tests {
        if first
            .as_deref()
            .is_none_or(|filter| filter.starts_with('-') || name.contains(filter))
        {
            println!("testing {name}");
            test();
        }
    }
    Ok(())
}
