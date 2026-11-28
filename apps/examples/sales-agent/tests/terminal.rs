use std::process::Command;
#[test]
fn terminal_lists_invokes_dispatches_and_reopens_recorded_runs() {
    let path = std::env::temp_dir().join(format!("sales-terminal-{}.sqlite", std::process::id()));
    let invoke = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_sales-agent"))
            .args(args)
            .env("AGENT360_EXAMPLE_DB", &path)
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
    assert_eq!(invoke(&["start-cli", "list", "agents"]), "hr\nsales\n");
    assert!(invoke(&["start-cli", "agent", "sales", "Qualify Acme"]).contains("750"));
    let run = invoke(&[
        "start-cli",
        "workflow",
        "sales-flow",
        "terminal-1",
        "\"Qualify Acme\"",
    ]);
    assert!(run.contains("succeeded"));
    let saved = invoke(&["start-cli", "inspect", "terminal-1"]);
    assert!(saved.contains("attempt_history"));
    assert!(
        invoke(&[
            "start-cli",
            "message",
            "sales",
            "terminal-event",
            "terminal-thread",
            "Qualify Acme"
        ])
        .contains("sales-flow")
    );
    std::fs::remove_file(path).unwrap();
}
