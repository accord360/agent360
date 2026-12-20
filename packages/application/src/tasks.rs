use crate::constants;
use agent360_core::{
    ComponentCall, Contract, Error, GraphTask, Invocation, Result, StepHost, telemetry,
};
use serde_json::Value;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub struct CallTask(pub ComponentCall);
impl GraphTask for CallTask {
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        if matches!(self.0, ComponentCall::Agent { .. }) {
            (None, Some("String"))
        } else {
            (None, None)
        }
    }
    fn execute(
        &self,
        input: Value,
        host: &dyn StepHost,
        context: &Invocation,
    ) -> Result<agent360_core::TaskOutcome> {
        host.call(&self.0, input, context)
    }
    fn references(&self) -> Vec<ComponentCall> {
        vec![self.0.clone()]
    }
}
/// Runs only a configured packaged function in a separately configured environment.
/// Python isolation flags are reproducibility aids, not a security sandbox.
pub struct PythonFunction {
    pub interpreter: PathBuf,
    pub package_root: PathBuf,
    pub module: String,
    pub function: String,
    pub python_version: String,
    pub requirements_lock: PathBuf,
    pub timeout: Duration,
    pub environment: std::collections::BTreeMap<String, String>,
    pub input: Contract,
    pub output: Contract,
}
impl GraphTask for PythonFunction {
    fn execute(
        &self,
        input: Value,
        _: &dyn StepHost,
        context: &Invocation,
    ) -> Result<agent360_core::TaskOutcome> {
        let mut signal = context
            .trace
            .as_ref()
            .map(|c| telemetry::Operation::continue_from(telemetry::PYTHON, c))
            .unwrap_or_else(|| telemetry::Operation::start(telemetry::PYTHON));
        let _context = signal.enter_context();
        self.input.validate(&input)?;
        if !self.interpreter.is_absolute()
            || !self.package_root.is_absolute()
            || self.timeout.is_zero()
            || self.module.is_empty()
            || self.function.is_empty()
            || !self
                .module
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            || !self
                .function
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(Error("invalid packaged Python configuration".into()));
        }
        let lock =
            std::fs::read_to_string(&self.requirements_lock).map_err(|e| Error(e.to_string()))?;
        if lock
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.trim().starts_with('#'))
            .any(|line| line.split("==").count() != 2)
        {
            return Err(Error("Python dependencies must be exact == pins".into()));
        }
        let bytes = serde_json::to_vec(&input).map_err(|e| Error(e.to_string()))?;
        if bytes.len() as u64 > constants::MAX_PROCESS_BYTES {
            return Err(Error("Python input limit exceeded".into()));
        }
        if cfg!(not(unix)) {
            return Err(Error(
                "packaged Python currently requires Unix process groups".into(),
            ));
        }
        let mut command = Command::new(&self.interpreter);
        command
            .arg("-I")
            .arg("-c")
            .arg(constants::PYTHON_RUNNER)
            .arg(&self.package_root)
            .arg(&self.module)
            .arg(&self.function)
            .arg(&self.python_version)
            .arg(lock)
            .env_clear()
            .envs(&self.environment)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|e| Error(e.to_string()))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error("missing Python stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error("missing Python stdout".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| Error("missing Python stderr".into()))?;
        let writer = std::thread::spawn(move || stdin.write_all(&bytes));
        let read = |stream: Box<dyn Read + Send>| {
            std::thread::spawn(move || {
                let mut bytes = vec![];
                stream
                    .take(constants::MAX_PROCESS_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .map(|_| bytes)
            })
        };
        let output = read(Box::new(stdout));
        let errors = read(Box::new(stderr));
        let start = Instant::now();
        let mut timed_out = false;
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|e| Error(e.to_string()))? {
                break status;
            }
            if start.elapsed() >= self.timeout {
                timed_out = true;
                #[cfg(unix)]
                {
                    let _ = nix::sys::signal::killpg(
                        nix::unistd::Pid::from_raw(child.id() as i32),
                        nix::sys::signal::Signal::SIGKILL,
                    );
                }
                let _ = child.kill();
                break child.wait().map_err(|e| Error(e.to_string()))?;
            }
            std::thread::sleep(Duration::from_millis(constants::PROCESS_POLL_MS));
        };
        #[cfg(unix)]
        {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(child.id() as i32),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
        let _ = writer.join();
        let output = output
            .join()
            .map_err(|_| Error("Python output reader panicked".into()))?
            .map_err(|e| Error(e.to_string()))?;
        let errors = errors
            .join()
            .map_err(|_| Error("Python error reader panicked".into()))?
            .map_err(|e| Error(e.to_string()))?;
        if timed_out {
            return Err(Error("Python function timed out".into()));
        }
        if !status.success() {
            return Err(Error(format!(
                "packaged Python function failed: {}",
                String::from_utf8_lossy(&errors).trim()
            )));
        }
        if output.len() as u64 > constants::MAX_PROCESS_BYTES {
            return Err(Error("Python output limit exceeded".into()));
        }
        let value = serde_json::from_slice(&output)
            .map_err(|e| Error(format!("invalid Python JSON: {e}")))?;
        self.output.validate(&value)?;
        signal.success();
        Ok(agent360_core::TaskOutcome::Completed(value))
    }
}
