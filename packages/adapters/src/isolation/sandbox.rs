use super::{Grant, denied};
use agent360_core::{Result, unix_time_ms};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Trusted local Linux image with GNU timeout and /bin/sh. No registries or host mounts.
pub struct Sandbox(String);
pub struct JobHandle {
    id: String,
    deadline: Instant,
    grant: Grant,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Exited(i32),
    TimedOut,
    Revoked,
}

fn docker(args: &[&str]) -> Result<String> {
    let out = Command::new("docker")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| denied())?;
    if !out.status.success() {
        return Err(denied());
    }
    Ok(String::from_utf8(out.stdout)
        .map_err(|_| denied())?
        .trim()
        .into())
}
fn is_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
impl Sandbox {
    pub fn local(image: &str) -> Result<Self> {
        if !image.strip_prefix("sha256:").is_some_and(is_id) {
            return Err(denied());
        }
        if docker(&[
            "image",
            "inspect",
            "--format",
            "{{.Os}} {{len .Config.Volumes}}",
            image,
        ])? != "linux 0"
        {
            return Err(denied());
        }
        Ok(Self(image.into()))
    }
    pub fn spawn(
        &self,
        run: &str,
        grant: &Grant,
        script: &str,
        seconds: u32,
        egress: bool,
    ) -> Result<JobHandle> {
        grant.check(run, "sandbox")?;
        if egress || !(1..=60).contains(&seconds) || script.len() > 16384 {
            return Err(denied());
        }
        let limit = Duration::from_secs(seconds.into());
        let id = docker(&[
            "create",
            "--pull=never",
            "--network=none",
            "--cap-drop=ALL",
            "--read-only",
            "--security-opt=no-new-privileges",
            "--user=65534:65534",
            "--cpus=0.25",
            "--memory=64m",
            "--memory-swap=64m",
            "--pids-limit=32",
            "--log-driver=none",
            "--no-healthcheck",
            "--ipc=none",
            "--entrypoint=/usr/bin/timeout",
            &self.0,
            "-s",
            "KILL",
            &seconds.to_string(),
            "/bin/sh",
            "-c",
            script,
        ])?;
        if !is_id(&id) {
            return Err(denied());
        }
        let job = JobHandle {
            id,
            deadline: Instant::now() + limit,
            grant: grant.clone(),
        };
        grant.check(run, "sandbox")?;
        if grant.expires.saturating_sub(unix_time_ms()) < u64::from(seconds) * 1000 {
            return Err(denied());
        }
        docker(&["start", &job.id])?;
        Ok(job)
    }
}
impl JobHandle {
    pub fn wait(self) -> Result<Outcome> {
        loop {
            if self.grant.expired() {
                return Ok(Outcome::Revoked);
            }
            let state = docker(&[
                "inspect",
                "--format",
                "{{.State.Running}} {{.State.ExitCode}}",
                &self.id,
            ])?;
            if let Some(code) = state.strip_prefix("false ") {
                let code = code.parse().map_err(|_| denied())?;
                if code == 137 && Instant::now() >= self.deadline {
                    return Ok(Outcome::TimedOut);
                }
                return Ok(Outcome::Exited(code));
            }
            if Instant::now() >= self.deadline {
                return Ok(Outcome::TimedOut);
            }
            std::thread::sleep(Duration::from_millis(50))
        }
    }
}
impl Drop for JobHandle {
    fn drop(&mut self) {
        let _ = docker(&["rm", "--force", &self.id]);
    }
}
