use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_agent360"))
        .env_clear()
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn echo_application_selects_application_commands_and_reports_failures() {
    for arguments in [
        &["start-cli", "list", "agents"][..],
        &["start-cli", "agent", "demo", "hello"],
        &["start-cli", "list", "tools"],
        &["start-cli", "list", "surfaces"],
        &["start-cli", "list", "triggers"],
        &["start-cli", "list", "mcp-servers"],
        &["--help"],
    ] {
        let output = run(arguments);
        assert!(
            output.status.success(),
            "{arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if arguments == ["start-cli", "list", "agents"] {
            assert_eq!(String::from_utf8(output.stdout).unwrap(), "demo\n");
        } else if arguments.get(1) == Some(&"agent") {
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                "Echo tool returned: \"hello\"\n"
            );
        }
    }
    for arguments in [
        &["invalid-mode"][..],
        &["start-cli", "invalid-command"],
        &["start-cli", "agent", "missing", "hello"],
    ] {
        let output = run(arguments);
        assert!(!output.status.success(), "{arguments:?}");
        // Structured diagnostics may precede the final user-facing error.
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .last()
                .is_some_and(|line| line.starts_with("agent360: "))
        );
    }
}

#[test]
fn default_and_explicit_demo_use_the_same_snapshot() {
    let default = run(&[]);
    let explicit = run(&["demo"]);
    assert!(default.status.success());
    assert!(explicit.status.success());
    let snapshot: serde_json::Value = serde_json::from_slice(&default.stdout).unwrap();
    assert_eq!(snapshot["input"], "Hello, Agent360!");
    assert_eq!(default.stdout, explicit.stdout);
}
