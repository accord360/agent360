//! Host-supplied transports must enforce hard resource limits remotely and use
//! bounded I/O. They receive only source, a receipt key and execution limits.
use crate::{
    Error, Result,
    mounted::{
        Call, Capabilities, Dispatch, Manifest, ProcessControl, Provider, SandboxBackend, View,
    },
};
use std::time::{Duration, Instant};

pub struct WorkerIsolation {
    pub revision: String,
    pub no_network: bool,
    pub no_host_files: bool,
    pub no_credentials: bool,
    pub hard_deadline: bool,
    pub memory_limit_bytes: u64,
}
pub trait RemoteWorker: Send + Sync {
    fn isolation(&self) -> Result<WorkerIsolation>;
    /// Atomically verify the pinned revision and limits before starting.
    fn start(
        &self,
        key: &str,
        revision: &str,
        source: &str,
        timeout_ms: u64,
        output_bytes: usize,
    ) -> Result<Box<dyn RemoteJob>>;
}
pub trait RemoteJob: Send {
    /// Nonblocking status check. Return only stripped source, never an executable.
    fn poll(&mut self) -> Result<Option<Vec<u8>>>;
    /// Stop and remove all resources. Must also handle a finished job.
    fn close(&mut self) -> Result<()>;
}
pub struct RemoteTypescript {
    worker: Box<dyn RemoteWorker>,
    revision: String,
}
fn invalid() -> Error {
    Error("remote TypeScript isolation or execution failed".into())
}
impl RemoteTypescript {
    pub fn new(worker: Box<dyn RemoteWorker>, revision: &str) -> Result<Self> {
        let backend = Self {
            worker,
            revision: revision.into(),
        };
        backend.capabilities()?;
        Ok(backend)
    }
}
impl SandboxBackend for RemoteTypescript {
    fn capabilities(&self) -> Result<Capabilities> {
        let profile = self.worker.isolation()?;
        if profile.revision.trim().is_empty()
            || profile.revision != self.revision
            || !profile.no_network
            || !profile.no_host_files
            || !profile.no_credentials
            || !profile.hard_deadline
            || !(1..=128 * 1024 * 1024).contains(&profile.memory_limit_bytes)
        {
            return Err(invalid());
        }
        Ok(Capabilities {
            provider: Provider::Custom,
            revision: self.revision.clone(),
            isolated: true,
            commands: vec!["typescript-v1".into()],
            staged: false,
            shared: false,
            desktop: false,
            duplex: false,
            max_ms: 10000,
            max_bytes: 16384,
        })
    }
    fn accepts(&self, call: &Call) -> Result<()> {
        if call.command != "typescript-v1"
            || !call.arguments.is_empty()
            || call.stdin.len() > 16384
            || std::str::from_utf8(&call.stdin).is_err()
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn execute(&self, j: Dispatch<'_>, ctrl: &mut dyn ProcessControl) -> Result<(i32, Manifest)> {
        self.accepts(j.call)?;
        self.capabilities()?.validate(j.spec)?;
        if !matches!(j.spec.view, View::ToolsOnly)
            || !j.spec.isolated
            || !j.input.is_empty()
            || j.shared.is_some()
            || j.spec.timeout_ms == 0
        {
            return Err(invalid());
        }
        ctrl.check()?;
        let until = Instant::now() + Duration::from_millis(j.spec.timeout_ms);
        let mut job = self.worker.start(
            j.key,
            &self.revision,
            std::str::from_utf8(&j.call.stdin).map_err(|_| invalid())?,
            j.spec.timeout_ms,
            j.spec.max_output_bytes,
        )?;
        let check = |ctrl: &dyn ProcessControl| {
            ctrl.check()?;
            if Instant::now() >= until {
                return Err(invalid());
            }
            Ok(())
        };
        let result = (|| loop {
            check(ctrl)?;
            if let Some(bytes) = job.poll()? {
                check(ctrl)?;
                if bytes.len() > j.spec.max_output_bytes || std::str::from_utf8(&bytes).is_err() {
                    return Err(invalid());
                }
                break Ok(bytes);
            }
            std::thread::sleep(Duration::from_millis(2));
        })();
        job.close()?;
        let bytes = result?;
        check(ctrl)?;
        ctrl.chunk(false, &bytes)?;
        Ok((0, Manifest::new()))
    }
}
