use std::{fs, path::Path, process::Command};

/// A second Cargo project verifies that only public, declared dependencies are needed.
#[test]
#[ignore = "invokes a separate offline Cargo build"]
fn standalone_project() {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = std::env::temp_dir().join(format!("agent360-sdk-example-{}", std::process::id()));
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO"))
            .current_dir(sdk)
            .args(["run", "--offline", "--quiet"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    run(&[
        "--locked",
        "--example",
        "scaffold",
        "--",
        root.to_str().unwrap(),
    ]);
    let tree = root.join("src/agent360_src");
    fs::write(
        tree.join("agents/unregistered.rs"),
        "compile_error!(\"must not load unregistered files\");",
    )
    .unwrap();
    let manifest = root.join("Cargo.toml");
    let build = |args: &[&str]| {
        run(&[
            &[
                "--manifest-path",
                manifest.to_str().unwrap(),
                "--target-dir",
                "../../target",
                "--",
            ][..],
            args,
        ]
        .concat())
    };
    build(&["generate"]);
    let first = build(&["check"]);
    let index = root.join("studio.bindings.json");
    let bytes = fs::read(&index).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("digests"));
    let report: serde_json::Value = serde_json::from_str(&first).unwrap();
    let entries = &report["entries"];
    assert_eq!(
        entries["agent-tool/[\"analyst\",\"double\"]"]["dependencies"],
        serde_json::json!(["agent/analyst", "tool/double"])
    );
    assert!(entries["agent-tool/[\"reader\",\"double\"]"].is_null());
    assert_eq!(
        entries["tool/double"]["files"][0]["path"],
        "src/agent360_src/tools/double.rs"
    );
    assert!(build(&[]).contains("analyst returned 42, reader denied"));
    fs::remove_file(&index).unwrap();
    build(&["generate"]);
    assert_eq!(first, build(&["check"]));
    fs::write(
        tree.join("agents/prompts/analyst.md"),
        "Use the approved tool.\n",
    )
    .unwrap();
    let changed = build(&["check"]);
    assert_ne!(changed, first);
    build(&["generate"]);
    assert_eq!(bytes, fs::read(&index).unwrap());
    fs::remove_dir_all(root).unwrap();
}
