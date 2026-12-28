use super::compose::Plan;
use super::*;
use serde_json::{Value, json};
use std::{net::TcpListener, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};
fn docker(plan: &Plan, dir: &Path, args: &[&str], limit: u64) -> Res<Vec<u8>> {
    let failure =
        "Docker Compose failed. Check Docker, project inputs and service health with studio doctor";
    let render = plan.render()?;
    let mut command = Command::new("docker");
    command.env_clear();
    for k in [
        "PATH",
        "HOME",
        "USER",
        "TMPDIR",
        "DOCKER_HOST",
        "DOCKER_CONTEXT",
        "DOCKER_CONFIG",
        "SSH_AUTH_SOCK",
        "STUDIO_NPMRC",
    ]
    .into_iter()
    .map(str::to_string)
    .chain(plan.required())
    {
        if let Some(v) = env::var_os(&k) {
            command.env(&k, v);
        }
    }
    if plan.projects.iter().any(|p| p.gtm)
        && let Some(token) = env::var_os("AGENT360_EXAMPLE_STUDIO_TOKEN")
    {
        command.env("AGENT360_EXAMPLE_STUDIO_TOKEN", token);
    }
    if plan.settings.slack != "off" {
        for suffix in [
            "BOT_TOKEN",
            "APP_TOKEN",
            "SIGNING_SECRET",
            "PUBLIC_BASE_URL",
        ] {
            let k = format!("AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_{suffix}");
            if let Some(v) = env::var_os(&k) {
                command.env(&k, v);
            }
        }
    }
    // Feed the verified render, never a mutable checkout override or a discovered .env.
    command
        .current_dir(dir)
        .args([
            "compose",
            "--env-file",
            "/dev/null",
            "--project-directory",
            text(dir)?,
            "--project-name",
            &plan.stack,
            "--file",
            "-",
        ])
        .args(args);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| failure)?;
    runtime
        .block_on(execute(
            command,
            &render,
            Duration::from_secs(limit),
            async {
                let _ = tokio::signal::ctrl_c().await;
            },
        ))
        .map_err(|reason| format!("{reason} (compose {})", args.first().unwrap_or(&"command")))
}

async fn execute(
    mut command: Command,
    render: &str,
    limit: Duration,
    interrupt: impl Future<Output = ()>,
) -> Res<Vec<u8>> {
    let failure =
        "Docker Compose failed. Check Docker, project inputs and service health with studio doctor";
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| failure)?;
    let mut pipe = child.stdin.take().ok_or(failure)?;
    let mut out = child.stdout.take().ok_or(failure)?.take(2_097_153);
    let mut bytes = Vec::new();
    let completion = async {
        let write = async {
            pipe.write_all(render.as_bytes()).await?;
            drop(pipe);
            Ok::<_, std::io::Error>(())
        };
        let (_, size, status) = tokio::try_join!(write, out.read_to_end(&mut bytes), child.wait())
            .map_err(|_| failure)?;
        check(status.success() && size <= 2_097_152, failure)
    };
    let result = tokio::select! {
        status = completion => status,
        _ = tokio::time::sleep(limit) => Err("Docker Compose timed out. Inspect studio status and retry".into()),
        _ = interrupt => Err("Docker Compose interrupted. Inspect studio status and retry".into()),
    };
    if result.is_err() {
        let _ = child.kill().await;
    }
    result.map(|_| bytes)
}
fn running(plan: &Plan, dir: &Path) -> Res<Vec<Value>> {
    let data = docker(plan, dir, &["ps", "--all", "--format", "json"], 15)?;
    let mut rows = vec![];
    for v in serde_json::Deserializer::from_slice(&data).into_iter::<Value>() {
        match v.map_err(|_| "Invalid Docker Compose status")? {
            Value::Array(a) => rows.extend(a),
            v => rows.push(v),
        }
    }
    Ok(rows)
}
fn report(plan: &Plan, rows: &[Value], json_mode: bool) -> Res<bool> {
    let d: Value = serde_json::from_str(&plan.render()?).map_err(|_| MISSING)?;
    let mut services = json!({});
    let mut good = true;
    for k in d["services"].as_object().unwrap().keys() {
        let row = rows.iter().find(|v| v["Service"] == *k);
        let ready = row.is_some_and(|r| {
            if k == "telemetry-init" {
                r["State"] == "exited" && r["ExitCode"] == 0
            } else {
                r["State"] == "running"
                    && (d["services"][k]["healthcheck"].is_null() || r["Health"] == "healthy")
            }
        });
        let state = if ready {
            "ready"
        } else if row.is_some() {
            "unhealthy or stopped"
        } else {
            "absent"
        };
        services[k] = json!(state);
        good &= ready;
    }
    let mut urls = json!({});
    for p in &plan.projects {
        urls[&p.id] = json!(format!("http://127.0.0.1:{}", p.port));
    }
    let studio = format!("http://127.0.0.1:{}", plan.settings.studio_port);
    let others: Vec<_> = rows
        .iter()
        .filter_map(|r| r["Service"].as_str())
        .filter(|s| valid(s) && services[*s].is_null())
        .collect();
    if json_mode {
        println!(
            "{}",
            json!({"ok":good,"stack":plan.stack,"studio":studio,"projects":urls,"services":services,"other_services":others})
        )
    } else {
        println!(
            "{} · {studio}\nProjects {urls}\nServices {services}\nOutside selection {others:?}",
            plan.stack
        )
    }
    Ok(good)
}
fn validate_inputs(plan: &Plan, rows: &[Value]) -> Res<()> {
    for k in plan.required() {
        check(
            env::var(&k).is_ok_and(|v| !v.trim().is_empty()),
            &format!("Set {k} before starting the selected project"),
        )?
    }
    let cfg = &plan.settings;
    if !cfg.linked.is_empty() {
        check(
            env::var("AGENT360_LOCAL_ROLE").ok().as_ref() == Some(&cfg.linked)
                && env::var("AGENT360_LOCAL_REPOSITORY").ok().as_ref() == Some(&cfg.repository)
                && env::var("AGENT360_LOCAL_BRANCH").ok().as_ref() == Some(&cfg.branch)
                && file(&plan.root.join(".git/HEAD"))?.trim()
                    == format!("ref: refs/heads/{}", cfg.branch),
            "Check the trusted AGENT360_LOCAL_ROLE, AGENT360_LOCAL_BRANCH, AGENT360_LOCAL_REPOSITORY and current branch",
        )?;
    }
    if cfg.slack == "http" {
        let url =
            env::var("AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_PUBLIC_BASE_URL").unwrap_or_default();
        check(
            url.strip_prefix("https://")
                .is_some_and(|s| s.split('.').all(valid)),
            "Set a public HTTPS domain for Slack",
        )?;
    }
    if plan.root.join("apps/studio-api/Cargo.toml").exists() {
        let secret = env::var_os("STUDIO_NPMRC")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".npmrc")
            });
        check(
            secret.is_absolute() && secret.is_file(),
            "Set STUDIO_NPMRC to the private registry configuration file",
        )?;
    }
    for (service, port) in plan
        .projects
        .iter()
        .map(|p| (format!("{}-harness", p.key), p.port))
        .chain([("studio".into(), cfg.studio_port)])
    {
        let ours = rows.iter().any(|r| {
            r["Service"] == service
                && r["State"] == "running"
                && r["Publishers"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v["PublishedPort"] == port))
        });
        check(
            ours || TcpListener::bind(("127.0.0.1", port)).is_ok(),
            &format!("Port {port} for {service} is occupied. Choose a different setup port"),
        )?;
    }
    Ok(())
}
#[derive(PartialEq, Eq)]
pub(super) enum Action {
    Start,
    Status,
    Doctor,
}

pub fn run(op: Action, path: Option<&Path>, ids: Vec<String>, json: bool) -> Res<()> {
    let dir = saved(path)?;
    let _guard = if op == Action::Start {
        Some(compose::lock(&dir)?)
    } else {
        None
    };
    let mut plan = compose::validated(&dir)?;
    if !ids.is_empty() {
        plan.projects = select(plan.projects, ids, false)?;
    }
    let rows = running(&plan, &dir)?;
    if op != Action::Status {
        validate_inputs(&plan, &rows)?;
        docker(&plan, &dir, &["config", "--quiet"], 20)?;
    }
    if op == Action::Start {
        let mut args = vec![
            "up",
            "--detach",
            "--build",
            "--wait",
            "--wait-timeout",
            "180",
            "studio",
        ];
        if plan.settings.slack == "http" {
            args.push("ngrok");
        }
        if let Err(e) = docker(&plan, &dir, &args, 900) {
            if let Ok(rows) = running(&plan, &dir) {
                report(&plan, &rows, false)?;
            }
            return Err(e);
        }
        let good = report(&plan, &running(&plan, &dir)?, false)?;
        check(
            good,
            "Some services are unhealthy. Run studio doctor and retry start",
        )?;
        println!(
            "Sign in with the project's Studio token. For GTM use the private /studio-state/token on the harness."
        )
    } else {
        let good = report(&plan, &rows, json)?;
        if !good {
            return Err(
                "Services are not ready. Run agent360 studio start or inspect container health"
                    .into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn compose_is_bounded_and_interruptible() {
        fn slow() -> Command {
            let mut cmd = Command::new("sleep");
            cmd.arg("30");
            cmd
        }
        let timeout = execute(slow(), "", Duration::ZERO, std::future::pending())
            .await
            .unwrap_err();
        assert!(timeout.contains("timed out"));
        let cancelled = execute(slow(), "", Duration::from_secs(30), std::future::ready(()))
            .await
            .unwrap_err();
        assert!(cancelled.contains("interrupted"));
    }
}
