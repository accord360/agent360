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

impl Sandbox {
    /// The only input and output are bounded pipes. Neither payload appears
    /// in container metadata, process arguments, Docker logs or host files.
    pub fn format_json(
        &self,
        run: &str,
        grant: &Grant,
        input: &str,
        max_bytes: usize,
        timeout_ms: u64,
        authorized: impl Fn() -> bool,
    ) -> Result<String> {
        let text = self.pipe(
            run,
            grant,
            input,
            (max_bytes, timeout_ms),
            authorized,
            false,
        )?;
        let parse = |s: &str| serde_json::from_str::<serde_json::Value>(s).map_err(|_| denied());
        if parse(&text)? != parse(input)? {
            return Err(denied());
        }
        Ok(text)
    }
    /// Strip TypeScript annotations inside a pinned worker. No generated text is
    /// evaluated by Node. The host admits only the code-mode instruction set.
    pub(crate) fn typescript(
        &self,
        run: &str,
        grant: &Grant,
        input: &str,
        limits: (usize, u64),
        authorized: impl Fn() -> bool,
    ) -> Result<String> {
        self.pipe(run, grant, input, limits, authorized, true)
    }
    fn pipe(
        &self,
        run: &str,
        grant: &Grant,
        input: &str,
        (max_bytes, timeout_ms): (usize, u64),
        authorized: impl Fn() -> bool,
        typescript: bool,
    ) -> Result<String> {
        use std::io::{Read, Write};
        grant.check(run, "sandbox")?;
        if !authorized()
            || input.len() > 65536
            || !(1..=65536).contains(&max_bytes)
            || !(1..=30000).contains(&timeout_ms)
        {
            return Err(denied());
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let id = docker(&[
            "create",
            "--pull=never",
            "--interactive",
            "--network=none",
            "--cap-drop=ALL",
            "--read-only",
            "--security-opt=no-new-privileges",
            "--user=65534:65534",
            "--cpus=0.25",
            "--memory=64m",
            "--memory-swap=64m",
            "--pids-limit=16",
            "--log-driver=none",
            "--no-healthcheck",
            "--ipc=none",
            if typescript {
                "--entrypoint=/usr/local/bin/node"
            } else {
                "--entrypoint=/usr/local/bin/python3"
            },
            &self.0,
            if typescript {
                "--max-old-space-size=24"
            } else {
                "-I"
            },
            if typescript { "--no-warnings" } else { "-B" },
            if typescript { "-e" } else { "-c" },
            if typescript {
                r#"const src=require('node:fs').readFileSync(0,'utf8');const prefix='async function main(){\n';const body=require('node:module').stripTypeScriptTypes(prefix+src+'\n}');process.stdout.write(body.slice(prefix.length,-2))"#
            } else {
                "import sys,json;json.dump(json.load(sys.stdin),sys.stdout,sort_keys=True,indent=2,allow_nan=False)"
            },
        ])?;
        if !is_id(&id) {
            return Err(denied());
        }
        let job = JobHandle {
            id,
            deadline,
            grant: grant.clone(),
        };
        let valid = || !grant.expired() && Instant::now() < deadline && authorized();
        if !valid() {
            return Err(denied());
        }
        let mut command = Command::new("docker")
            .args(["start", "-ai", &job.id])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| denied())?;
        let mut sink = command.stdin.take().ok_or_else(denied)?;
        let source = command.stdout.take().ok_or_else(denied)?;
        let bytes = input.as_bytes().to_vec();
        let send = std::thread::spawn(move || sink.write_all(&bytes));
        let read = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            source
                .take(max_bytes as u64 + 1)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        let ok = loop {
            if !valid() {
                break false;
            }
            match command.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break false,
            }
        };
        if !ok {
            let _ = command.kill();
            let _ = command.wait();
            return Err(denied());
        }
        send.join().map_err(|_| denied())?.map_err(|_| denied())?;
        let output = read.join().map_err(|_| denied())?.map_err(|_| denied())?;
        if output.len() > max_bytes || !valid() {
            return Err(denied());
        }
        let text = String::from_utf8(output).map_err(|_| denied())?;
        Ok(text)
    }
}
