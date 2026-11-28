use std::process::Command;
#[test]
fn terminal_lists_invokes_dispatches_and_reopens_recorded_runs() {
    let path =
        std::env::temp_dir().join(format!("gtm-agents-terminal-{}.sqlite", std::process::id()));
    let invoke = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_gtm-agents"))
            .args(args)
            .env("AGENT360_EXAMPLE_DB", &path)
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
    assert!(invoke(&["start-cli", "agent", "gtm", "Qualify Acme"]).contains("750"));
    let run = invoke(&[
        "start-cli",
        "workflow",
        "gtm-flow",
        "terminal-1",
        "\"Qualify Acme\"",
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
    assert_eq!(attempt["input"], "Qualify Acme");
    assert!(attempt["output"].as_str().unwrap().contains("750"));
    assert!(
        invoke(&[
            "start-cli",
            "message",
            "gtm",
            "terminal-event",
            "terminal-thread",
            "Qualify Acme"
        ])
        .contains("gtm-flow")
    );
    std::fs::remove_file(path).unwrap();
}
