use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("agent360 studio {}", getrandom::u64().unwrap()));
        fs::create_dir(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }
    fn cmd(&self, verb: &str) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_agent360"));
        c.env_remove("AGENT360_PROJECT_BINDINGS")
            .env_remove("AGENT360_WORKSPACE_ROOT")
            .current_dir(&self.0)
            .args(["studio", verb]);
        c
    }
    fn app(&self, rel: &str, id: &str) {
        let dir = self.0.join(rel);
        fs::create_dir_all(dir.join("src/agent360_src")).unwrap();
        fs::write(
            dir.join("src/agent360_src/project.rs"),
            "compile_error!(\"should never run\");",
        )
        .unwrap();
        fs::write(dir.join("studio.bindings.json"),json!({"version":2,"project":id,"components":{format!("application/{id}"):["src/agent360_src/project.rs"]}}).to_string()).unwrap();
        fs::write(dir.join("Dockerfile"), "FROM scratch").unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            r#"[package]
name="fixture"
[dependencies]
agent360-sdk="1"
[package.metadata.agent360.studio]
version=1
port=3600
dockerfile="Dockerfile"
admin="/studio-ipc/admin.sock"
health="/health"
config=["MODEL_KEY"]
"#,
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
fn run(c: &mut Command, expect: bool) -> String {
    let o = c.output().unwrap();
    assert_eq!(
        o.status.success(),
        expect,
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout).unwrap()
}
fn compose(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p.join("docker-compose.yaml")).unwrap()).unwrap()
}
#[test]
fn settings_only_role_is_forwarded_to_the_private_writer() {
    let f = Fixture::new();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut cmd = f.cmd("setup");
    cmd.arg("--monorepo-root").arg(repo).args([
        "--path",
        "settings",
        "--linked",
        "settings",
        "--branch",
        "review",
        "--repository",
        "org/project",
    ]);
    run(&mut cmd, true);
    let config = compose(&f.0.join("settings"));
    let writer = &config["services"]["gtm-agents-writer"]["environment"];
    assert_eq!(writer["SOURCE_ROLE"], "settings");
    assert_eq!(writer["SOURCE_BRANCH"], "review");
    assert!(
        config["services"]["studio"]["environment"]
            .get("SOURCE_ROLE")
            .is_none()
    );
}

#[test]
fn gtm_and_optional_services() {
    let f = Fixture::new();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    for mode in ["off", "http", "socket"] {
        let mut c = f.cmd("setup");
        c.arg("--monorepo-root")
            .arg(repo)
            .args(["--path", mode, "--slack", mode]);
        if mode == "socket" {
            c.args([
                "--linked",
                "creator",
                "--branch",
                "dev",
                "--repository",
                "org/project",
            ]);
        }
        let out = run(c.env("GEMINI_API_KEY", "sensitive-fixture"), true);
        assert!(out.contains("gtm-agents") && out.contains("agent360 studio start"));
        let d = compose(&f.0.join(mode));
        assert!(!d.to_string().contains("sensitive-fixture"));
        let svc = &d["services"];
        assert_eq!(svc["ngrok"].is_object(), mode == "http");
        assert!(svc["gtm-agents-harness"].is_object() && svc["gtm-agents-postgres"].is_object());
        assert!(
            svc["studio"]["environment"]
                .to_string()
                .contains("gtm-agents-demo")
        );
        assert!(!svc["studio"].to_string().contains("docker.sock"));
        let probes = svc["gtm-agents-harness"]["healthcheck"]["test"]
            .as_array()
            .unwrap();
        for target in [
            "victoria-traces:10428",
            "victoria-logs:9428",
            "victoria-metrics:8428",
        ] {
            assert!(probes.contains(&serde_json::json!(format!("http://{target}/health"))));
        }
        if mode == "off" {
            assert_eq!(svc.as_object().unwrap().len(), 7);
        }
        if mode == "socket" {
            let w = &svc["gtm-agents-writer"];
            assert_eq!(w["network_mode"], "none");
            assert!(!w.to_string().contains("GEMINI"));
        }
    }
}
#[test]
fn standalone_safe_repeat_and_drift() {
    let f = Fixture::new();
    run(&mut f.cmd("setup"), false);
    f.app(".", "sales");
    let dir = f.0.join(".agent360/studio");
    run(&mut f.cmd("setup"), true);
    let bytes = fs::read(dir.join("studio.toml")).unwrap();
    run(&mut f.cmd("setup"), true);
    assert_eq!(bytes, fs::read(dir.join("studio.toml")).unwrap());
    let lock = fs::File::open(&dir).unwrap();
    lock.try_lock().unwrap();
    run(&mut f.cmd("setup"), false);
    drop(lock);
    fs::write(dir.join("docker-compose.yaml"), "my edits").unwrap();
    for op in ["start", "doctor", "setup"] {
        run(&mut f.cmd(op), false);
    }
    assert_eq!(
        fs::read_to_string(dir.join("docker-compose.yaml")).unwrap(),
        "my edits"
    );
    run(
        f.cmd("setup")
            .args(["--path", "out dir", "--monorepo-root", "."]),
        true,
    );
    assert!(compose(&f.0.join("out dir"))["services"]["sales-harness"].is_object());
    run(f.cmd("start").current_dir(f.0.join("out dir")), false);
    run(f.cmd("setup").args(["--monorepo-root", "missing"]), false);
}
#[test]
fn discovery_and_grants() {
    let f = Fixture::new();
    for id in ["sales", "support"] {
        f.app(&format!("apps/examples/{id}"), id);
    }
    fs::write(f.0.join("Cargo.toml"), "[workspace]").unwrap();
    for args in [
        vec![],
        vec!["--project", "sales", "--project", "sales"],
        vec!["--project", "x"],
    ] {
        run(f.cmd("setup").args(args), false);
    }
    assert!(!f.0.join(".agent360").exists());
    run(
        f.cmd("setup").args([
            "--project",
            "support",
            "--project",
            "sales",
            "--path",
            "both",
        ]),
        true,
    );
    let d = compose(&f.0.join("both"));
    let svc = &d["services"];
    assert_ne!(
        svc["sales-harness"]["ports"],
        svc["support-harness"]["ports"]
    );
    assert_ne!(
        svc["sales-harness"]["networks"],
        svc["support-harness"]["networks"]
    );
    let manifest = "version=1\n[[projects]]\nid='sales'\nroot='apps/examples/sales'\napplication='sales'\n[[projects]]\nid='support'\nroot='apps/examples/support'\napplication='support'\n";
    fs::write(f.0.join("agent360.workspace.toml"), manifest).unwrap();
    run(f.cmd("setup").args(["--project", "sales"]), false);
    let grant = || {
        let mut c = f.cmd("setup");
        c.env("AGENT360_WORKSPACE_ROOT", &f.0).env(
            "AGENT360_PROJECT_BINDINGS",
            r#"[{"id":"sales","root":"apps/examples/sales","application":"sales"}]"#,
        );
        c
    };
    run(&mut grant(), false);
    run(grant().args(["--project", "support"]), false);
    run(grant().args(["--project", "sales"]), true);
    fs::write(
        f.0.join("agent360.workspace.toml"),
        manifest.replace("apps/examples/support", "apps/examples/sales/sub"),
    )
    .unwrap();
    run(grant().args(["--project", "sales"]), false);
}
#[test]
fn invalid_recipes_and_bindings() {
    let f = Fixture::new();
    f.app(".", "sales");
    let cargo = f.0.join("Cargo.toml");
    let body = fs::read_to_string(&cargo).unwrap();
    for extra in ["command='unsafe'", "mounts=['/']", "services=['unknown']"] {
        fs::write(&cargo, format!("{body}{extra}")).unwrap();
        run(&mut f.cmd("setup"), false);
    }
    fs::write(cargo, body).unwrap();
    fs::write(f.0.join("studio.bindings.json"), "{}").unwrap();
    run(&mut f.cmd("setup"), false);
    assert!(!f.0.join(".agent360").exists());
}
#[cfg(unix)]
#[test]
fn no_symlink_or_selector_collision() {
    let f = Fixture::new();
    f.app("apps/examples/x", "a_b");
    f.app("apps/examples/y", "a-b");
    fs::write(f.0.join("Cargo.toml"), "[workspace]").unwrap();
    run(f.cmd("setup").args(["--project", "a_b"]), false);
    std::os::unix::fs::symlink(f.0.join("apps/examples/x"), f.0.join("link")).unwrap();
    run(
        f.cmd("setup")
            .args(["--path", "link", "--monorepo-root", "apps/examples/y"]),
        false,
    );
}

#[test]
fn interruption_completes_only_an_intact_transaction() {
    let f = Fixture::new();
    f.app(".", "app");
    run(&mut f.cmd("setup"), true);
    let d = f.0.join(".agent360/studio");
    let pending = d.join(".studio-pending");
    fs::create_dir(&pending).unwrap();
    use sha2::{Digest, Sha256};
    let mut journal = vec![];
    for k in ["docker-compose.yaml", "studio.toml"] {
        let data = fs::read(d.join(k)).unwrap();
        let digest = Sha256::digest(data)
            .iter()
            .fold(String::new(), |mut acc, b| {
                use std::fmt::Write;
                write!(acc, "{b:02x}").unwrap();
                acc
            });
        journal.push(("", digest));
    }
    fs::rename(d.join("studio.toml"), pending.join("studio.toml")).unwrap();
    fs::write(
        pending.join("journal"),
        serde_json::to_string(&journal).unwrap(),
    )
    .unwrap();
    run(&mut f.cmd("setup"), true);
    assert!(d.join("studio.toml").exists() && !pending.exists());
    run(f.cmd("setup").args(["--studio-port", "38891"]), false);
    run(
        f.cmd("setup").args(["--studio-port", "38891", "--update"]),
        true,
    );
    assert!(
        compose(&d)["services"]["studio"]["ports"]
            .to_string()
            .contains("38891")
    );
}

#[cfg(unix)]
#[test]
fn launch_only_validated_subset_and_keep_saved_defaults() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    for name in ["alpha", "beta"] {
        f.app(&format!("apps/examples/{name}"), name);
    }
    fs::write(f.0.join("Cargo.toml"), "[workspace]\n").unwrap();
    let dest = f.0.join("outside studio");
    let mut setup = f.cmd("setup");
    run(
        setup.arg("--path").arg(&dest).args([
            "--project",
            "alpha",
            "--project",
            "beta",
            "--studio-port",
            "43678",
            "--api-port",
            "43679",
        ]),
        true,
    );
    let saved = fs::read(dest.join("studio.toml")).unwrap();
    let script = f.0.join("docker");
    fs::write(
        &script,
        r#"#!/bin/sh
set -eu
test -z "${UNRELATED_PASSWORD:-}"
test -z "${COMPOSE_FILE:-}"
test "$1" = compose
test "$2" = --env-file
test "$3" = /dev/null
test "$4" = --project-directory
test "$5" = "$PWD"
test "$6" = --project-name
test "$8" = --file
test "$9" = -
shift 9
printf '%s\n' "$*" >> calls
cat > "render-$1"
if test "$1" = up; then
 test "$*" = "up --detach --build --wait --wait-timeout 180 studio"
 test ! -f broken || { echo 'DO-NOT-LEAK' >&2; exit 1; }
 touch started
fi
if test "$1" = ps && test -e started; then
 for s in studio alpha-harness beta-harness; do
 printf '{"Service":"%s","State":"running","Health":"healthy","Command":"DO-NOT-LEAK"}\n' "$s"
 done
fi
"#,
    )
    .unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
    let cmd = |op: &str| {
        let mut c = f.cmd(op);
        c.arg("--path")
            .arg(&dest)
            .env("PATH", format!("{}:/usr/bin:/bin", f.0.display()))
            .env("AGENT360_ALPHA_MODEL_KEY", "DO-NOT-LEAK")
            .env("AGENT360_BETA_MODEL_KEY", "DO-NOT-LEAK")
            .env("COMPOSE_FILE", "wrong")
            .env("UNRELATED_PASSWORD", "fixture");
        c
    };
    let inactive = run(cmd("status").arg("--json"), false);
    assert!(inactive.contains("absent"));
    let missing = run(
        cmd("doctor")
            .arg("--json")
            .env_remove("AGENT360_BETA_MODEL_KEY"),
        false,
    );
    assert!(missing.contains("AGENT360_BETA_MODEL_KEY"));
    let guard = std::net::TcpListener::bind("127.0.0.1:43678").unwrap();
    run(&mut cmd("start"), false);
    assert!(!dest.join("render-up").exists());
    drop(guard);
    let out = run(cmd("start").args(["--project", "alpha"]), true);
    assert!(!out.contains("DO-NOT-LEAK"));
    let subset = fs::read_to_string(dest.join("render-up")).unwrap();
    assert!(
        subset.contains("alpha-harness")
            && !subset.contains("beta")
            && !subset.contains("DO-NOT-LEAK")
    );
    for _ in 0..2 {
        run(&mut cmd("start"), true);
    }
    let full = fs::read_to_string(dest.join("render-up")).unwrap();
    assert!(full.contains("alpha-harness") && full.contains("beta-harness"));
    let calls = fs::read_to_string(dest.join("calls")).unwrap();
    assert_eq!(calls.lines().filter(|s| s.starts_with("up ")).count(), 3);
    for op in ["status", "doctor"] {
        let out = run(cmd(op).arg("--json"), true);
        assert!(!out.contains("DO-NOT-LEAK"));
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["ok"], true);
    }
    fs::write(dest.join("broken"), "").unwrap();
    let err = cmd("start").output().unwrap();
    assert!(!err.status.success() && !String::from_utf8_lossy(&err.stderr).contains("DO-NOT-LEAK"));
    assert_eq!(saved, fs::read(dest.join("studio.toml")).unwrap());
    let mut bad = cmd("start");
    run(bad.args(["--project", "unknown"]), false);
    fs::write(dest.join("docker-compose.yaml"), "changed").unwrap();
    run(&mut cmd("start"), false);
}

#[test]
fn clap_help_and_invalid_options_are_side_effect_free() {
    let fixture = Fixture::new();
    fixture.app(".", "simple");
    let help = run(fixture.cmd("--help").env("PATH", ""), true);
    for name in [
        "setup",
        "start",
        "status",
        "doctor",
        "gtm-agents",
        "--project sales --project support",
    ] {
        assert!(help.contains(name));
    }
    let setup = run(fixture.cmd("setup").arg("--help").env("PATH", ""), true);
    for flag in [
        "--path",
        "--monorepo-root",
        "--linked",
        "--project",
        "--slack",
        "--api-port",
    ] {
        assert!(setup.contains(flag));
    }
    for invalid in [
        &["--studio-port", "0"][..],
        &["--api-port", "65536"],
        &["--slack", "unsafe"],
        &["--linked", "creator"],
        &["--branch", "main"],
        &["--path", "out", "--path", "other"],
        &["--json"],
    ] {
        let output = fixture
            .cmd("setup")
            .args(invalid)
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{invalid:?}");
        assert!(output.stdout.is_empty());
    }
    for dir in [".agent360", "out", "other"] {
        assert!(!fixture.0.join(dir).exists());
    }
    let args = ["--path=out", "--project=simple", "--studio-port=45123"];
    run(fixture.cmd("setup").args(args).env("PATH", ""), true);
    assert!(fixture.0.join("out/studio.toml").exists());
}

#[test]
fn approval_codes_may_start_with_a_hyphen() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    fs::set_permissions(&fixture.0, fs::Permissions::from_mode(0o700)).unwrap();
    let code = format!("-{}", "a".repeat(42));
    run(
        fixture
            .cmd("approve-source")
            .arg(&code)
            .env("AGENT360_SOURCE_APPROVAL_DIR", &fixture.0),
        true,
    );
    assert!(fixture.0.join(code).is_file());
}
