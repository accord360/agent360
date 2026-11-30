use std::process::Command;
#[test]
fn terminal_progress_uses_stderr_and_keeps_the_answer_on_stdout() {
    let result = Command::new(env!("CARGO_BIN_EXE_gtm-agents"))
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

#[test]
fn terminal_lists_invokes_dispatches_and_reopens_recorded_runs() {
    let path =
        std::env::temp_dir().join(format!("gtm-agents-terminal-{}.sqlite", std::process::id()));
    let invoke = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_gtm-agents"))
            .args(args)
            .env("AGENT360_EXAMPLE_DB", &path)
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
    assert_eq!(saved["release"], "gtm-agents-demo-v1");
    let step = &saved["steps"]["main/1:answer"];
    assert_eq!(step["node"], "answer");
    let attempt = &step["attempt_history"][0];
    assert_eq!(attempt["step"], "main/1:answer");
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

#[test]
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
    assert!(String::from_utf8_lossy(&missing.stderr).contains("GEMINI_API_KEY"));
    let valid = command()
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
