use serde_json::Value;
use std::process::Command;
#[test]
fn parallel_python_and_approval_reopen_without_repeating_finished_attempts() {
    let path =
        std::env::temp_dir().join(format!("workflow-lab-test-{}.sqlite", std::process::id()));
    let python =
        std::env::var("AGENT360_TEST_PYTHON").unwrap_or_else(|_| "/usr/bin/python3".into());
    let version = Command::new(&python)
        .args(["-c", "import platform; print(platform.python_version())"])
        .output()
        .unwrap();
    assert!(version.status.success());
    let invoke = |mode: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_agent360-workflow-lab"))
            .arg(mode)
            .arg(&path)
            .env("AGENT360_PYTHON", &python)
            .env(
                "AGENT360_PYTHON_VERSION",
                String::from_utf8_lossy(&version.stdout).trim(),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let paused = invoke("run");
    assert_eq!(paused["status"], "waiting_for_approval");
    let approved = invoke("approve");
    assert_eq!(approved["status"], "succeeded");
    assert_eq!(
        approved["output"]["approved_quote"],
        serde_json::json!({"estimate":750,"budget":1200})
    );
    for (key, step) in paused["steps"].as_object().unwrap() {
        if step["output"] != Value::Null {
            assert_eq!(
                step["attempt_history"],
                approved["steps"][key]["attempt_history"]
            );
        }
    }
    assert_eq!(invoke("resume")["output"], approved["output"]);
    assert_eq!(invoke("loop")["output"], 3);
    std::fs::remove_file(path).unwrap();
}
