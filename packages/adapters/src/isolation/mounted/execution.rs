use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Capabilities {
    pub provider: Provider,
    pub revision: String,
    pub isolated: bool,
    pub commands: Vec<String>,
    pub staged: bool,
    pub shared: bool,
    pub desktop: bool,
    pub duplex: bool,
    pub max_ms: u64,
    pub max_bytes: usize,
}
impl Capabilities {
    pub fn validate(&self, d: &SandboxSpec) -> Result<()> {
        if self.provider != d.provider
            || self.revision.trim().is_empty()
            || d.isolated && !self.isolated
            || self.provider == Provider::Local
                && (self.isolated || self.shared || self.desktop || self.duplex)
        {
            return Err(Error("isolation_required".into()));
        }
        if d.timeout_ms > self.max_ms
            || d.max_output_bytes > self.max_bytes
            || d.commands.iter().any(|c| !self.commands.contains(c))
            || d.desktop && !self.desktop
            || d.lsp.is_some() && !self.duplex
            || match d.view {
                View::Shared { .. } => !self.shared || !self.isolated,
                View::Staged { .. } => !self.staged,
                _ => false,
            }
        {
            return Err(Error("unavailable".into()));
        }
        Ok(())
    }
}
#[derive(Clone, Serialize)]
pub struct Call {
    pub operation: String,
    pub command: String,
    pub arguments: BTreeMap<String, String>,
    pub stdin: Vec<u8>,
}
impl Call {
    pub fn new(operation: &str, command: &str) -> Self {
        Self {
            operation: operation.into(),
            command: command.into(),
            arguments: Default::default(),
            stdin: vec![],
        }
    }
}
pub type Manifest = BTreeMap<String, Vec<u8>>;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobResult {
    pub exit: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub candidates: Manifest,
}
impl JobResult {
    fn size(&self) -> usize {
        self.stdout.len()
            + self.stderr.len()
            + self.candidates.values().map(Vec::len).sum::<usize>()
    }
}
pub trait ProcessControl {
    fn check(&self) -> Result<()>;
    fn chunk(&mut self, stderr: bool, data: &[u8]) -> Result<()>;
}
pub struct Dispatch<'a> {
    pub call: &'a Call,
    pub spec: &'a SandboxSpec,
    pub input: &'a Manifest,
    pub key: &'a str,
    pub shared: Option<&'a SharedView<'a>>,
}
pub trait SandboxBackend: Send + Sync {
    fn capabilities(&self) -> Result<Capabilities>;
    fn accepts(&self, _call: &Call) -> Result<()> {
        Ok(())
    }
    fn verify_shared(&self, _view: &SharedView<'_>) -> Result<String> {
        Err(denied())
    }
    fn execute(
        &self,
        job: Dispatch<'_>,
        control: &mut dyn ProcessControl,
    ) -> Result<(i32, Manifest)>;
}
/// The store must reserve exclusively and durably before dispatch. Never replace uncertain intent.
pub trait JobReceipts: Send + Sync {
    fn reconcile(&self, key: &str, digest: &str) -> Result<Option<JobResult>>;
    fn reserve(&self, key: &str, digest: &str) -> Result<()>;
    fn finish(&self, key: &str, digest: &str, value: &JobResult) -> Result<()>;
}
pub struct SharedView<'a> {
    lease: &'a Lease,
    scope: &'a Scope,
    root: &'a str,
    proof: String,
}
impl SharedView<'_> {
    pub fn proof(&self) -> &str {
        &self.proof
    }
    pub fn read(&self, rel: &str) -> Result<FileView> {
        self.lease.read(
            self.scope,
            &format!("{}/{}", self.root.trim_end_matches('/'), rel),
        )
    }
}
pub struct Job<'a> {
    lease: &'a Lease,
    spec: &'a SandboxSpec,
    provider: &'a dyn SandboxBackend,
    caps: Capabilities,
    call: Call,
    key: String,
    digest: String,
    cancelled: AtomicBool,
    input: Manifest,
    shared: Option<SharedView<'a>>,
}
impl Lease {
    pub(super) fn check_sandbox(&self, s: &Scope, d: &SandboxSpec) -> Result<()> {
        self.check(s, "execute")?;
        d.validate(&self.spec)?;
        if s.authority(&d.workspace, &self.spec, &self.request)? != self.pin.owner {
            return Err(denied());
        }
        Ok(())
    }

    pub fn prepare<'a>(
        &'a self,
        s: &'a Scope,
        d: &'a SandboxSpec,
        b: &'a dyn SandboxBackend,
        c: Call,
    ) -> Result<Job<'a>> {
        self.check_sandbox(s, d)?;
        if !name(&c.operation)
            || !d.commands.contains(&c.command)
            || !self.request.commands.contains(&c.command)
            || c.stdin.len() > 65536
            || c.arguments.len() > 32
            || c.arguments
                .iter()
                .any(|(k, v)| !name(k) || v.len() > 1024 || v.contains('\0'))
        {
            return Err(denied());
        }
        let caps = b.capabilities()?;
        caps.validate(d)?;
        b.accepts(&c)?;
        let key = hash(&(s, &d.workspace, &d.binding, &c.operation))?;
        let mut input = Manifest::new();
        let mut shared = None;
        match &d.view {
            View::ToolsOnly => (),
            View::Staged { inputs, .. } => {
                for (rel, path) in inputs {
                    input.insert(rel.clone(), self.read(s, path)?.data);
                }
            }
            View::Shared { root } => {
                let (m, _) = self.route(root)?;
                if m.def.filesystem.mode != Access::ReadOnly
                    || !self.file_tools(s)?.contains(&Files::Read)
                {
                    return Err(denied());
                }
                let proof = hash(&(
                    &self.pin,
                    root,
                    &m.partition,
                    &self.pin.bindings[&m.def.path],
                    Access::ReadOnly,
                ))?;
                let v = SharedView {
                    lease: self,
                    scope: s,
                    root,
                    proof,
                };
                if b.verify_shared(&v)? != v.proof {
                    return Err(Error("view_mismatch".into()));
                }
                shared = Some(v);
            }
        }
        let digest = hash(&(&self.pin, d, &caps, &c, &input))?;
        Ok(Job {
            lease: self,
            spec: d,
            provider: b,
            caps,
            call: c,
            key,
            digest,
            cancelled: AtomicBool::new(false),
            input,
            shared,
        })
    }
}
struct Stream<'a> {
    job: &'a Job<'a>,
    scope: &'a Scope,
    grant: &'a Grant,
    start: Instant,
    result: JobResult,
    sink: &'a mut dyn FnMut(bool, &[u8]),
}
impl ProcessControl for Stream<'_> {
    fn check(&self) -> Result<()> {
        self.job.check(self.scope, self.grant)?;
        if self.start.elapsed() >= Duration::from_millis(self.job.spec.timeout_ms) {
            return Err(Error("timeout".into()));
        }
        Ok(())
    }
    fn chunk(&mut self, err: bool, bytes: &[u8]) -> Result<()> {
        self.check()?;
        if self.result.size() + bytes.len() > self.job.spec.max_output_bytes {
            return Err(Error("output_limit".into()));
        }
        if err {
            &mut self.result.stderr
        } else {
            &mut self.result.stdout
        }
        .extend_from_slice(bytes);
        (self.sink)(err, bytes);
        Ok(())
    }
}
impl Job<'_> {
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn cancel(&self, s: &Scope) -> Result<()> {
        self.lease.check(s, "execute")?;
        self.cancelled.store(true, Ordering::Release);
        Ok(())
    }
    pub fn close(&self, s: &Scope) -> Result<()> {
        self.cancel(s)
    }
    fn check(&self, s: &Scope, g: &Grant) -> Result<()> {
        self.lease.check(s, "execute")?;
        g.check(&self.digest, "launch")?;
        if self.cancelled.load(Ordering::Acquire) {
            return Err(Error("cancelled".into()));
        }
        Ok(())
    }
    fn refresh(&self, s: &Scope, g: &Grant) -> Result<()> {
        self.check(s, g)?;
        if self.caps != self.provider.capabilities()? {
            return Err(Error("stale_revision".into()));
        }
        self.provider.accepts(&self.call)?;
        if let Some(v) = &self.shared
            && self.provider.verify_shared(v)? != v.proof
        {
            return Err(denied());
        }
        if let View::Staged { inputs, .. } = &self.spec.view {
            for (rel, path) in inputs {
                if self.lease.read(s, path)?.data != self.input[rel] {
                    return Err(Error("stale_revision".into()));
                }
            }
        }
        self.check(s, g)
    }
    fn validate_output(&self, out: &JobResult) -> Result<()> {
        if out.size() > self.spec.max_output_bytes
            || !out.candidates.is_empty()
                && (out.exit != 0
                    || !matches!(&self.spec.view,View::Staged{outputs,..} if out.candidates.keys().all(|k|outputs.contains_key(k))))
        {
            return Err(Error("invalid_export".into()));
        }
        Ok(())
    }
    pub fn reconcile(
        &self,
        s: &Scope,
        g: &Grant,
        r: &dyn JobReceipts,
    ) -> Result<Option<JobResult>> {
        self.refresh(s, g)?;
        let previous = r.reconcile(&self.key, &self.digest)?;
        if let Some(out) = &previous {
            self.validate_output(out)?
        }
        self.check(s, g)?;
        Ok(previous)
    }
    pub fn run(
        &self,
        s: &Scope,
        g: &Grant,
        r: &dyn JobReceipts,
        sink: impl FnMut(bool, &[u8]),
    ) -> Result<JobResult> {
        use agent360_core::telemetry::{Operation, Reason, SANDBOX};
        if s != &self.lease.owner {
            return Err(denied());
        }
        let mut event = Operation::start(SANDBOX);
        let _guard = event.enter_context();
        let result = self.dispatch(s, g, r, sink);
        let reason = result.as_ref().err().map(|e| e.0.as_str());
        let adapter = match self.spec.provider {
            Provider::Docker => "docker",
            Provider::Local => "local",
            Provider::Custom => "custom",
        };
        event.workspace(
            &s.run,
            [&self.lease.pin.instance, &self.key, &s.consumer],
            adapter,
            result.as_ref().map_or(0, JobResult::size),
            matches!(reason, Some("cleanup_required" | "outcome_unknown")),
        );
        if let Ok(out) = &result
            && out.exit == 0
        {
            event.success()
        } else {
            event.reason(match reason {
                Some("timeout") => Reason::Timeout,
                Some("cancelled") => Reason::Cancelled,
                Some("cleanup_required" | "outcome_unknown") => Reason::ReconciliationRequired,
                Some("stale_revision") => Reason::StateConflict,
                Some("output_limit" | "invalid_export") => Reason::Truncated,
                Some("resource unavailable or access denied") => Reason::Forbidden,
                _ => Reason::ToolFailed,
            })
        }
        result
    }
    fn dispatch(
        &self,
        s: &Scope,
        g: &Grant,
        r: &dyn JobReceipts,
        mut sink: impl FnMut(bool, &[u8]),
    ) -> Result<JobResult> {
        if let Some(out) = self.reconcile(s, g, r)? {
            return Ok(out);
        }
        r.reserve(&self.key, &self.digest)?;
        self.refresh(s, g)?;
        let mut stream = Stream {
            start: Instant::now(),
            scope: s,
            grant: g,
            job: self,
            result: JobResult::default(),
            sink: &mut sink,
        };
        let (exit, candidates) = self.provider.execute(
            Dispatch {
                call: &self.call,
                spec: self.spec,
                input: &self.input,
                key: &self.key,
                shared: self.shared.as_ref(),
            },
            &mut stream,
        )?;
        stream.check()?;
        let out = JobResult {
            exit,
            candidates,
            ..stream.result
        };
        self.validate_output(&out)?;
        self.refresh(s, g)?;
        r.finish(&self.key, &self.digest, &out)?;
        self.check(s, g)?;
        Ok(out)
    }
    pub fn export(
        &self,
        s: &Scope,
        g: &Grant,
        r: &dyn JobReceipts,
        rel: &str,
        operation: &str,
    ) -> Result<Patch> {
        let View::Staged { outputs, .. } = &self.spec.view else {
            return Err(denied());
        };
        let mut result = self.reconcile(s, g, r)?.ok_or_else(denied)?;
        self.lease.propose(
            s,
            operation,
            outputs.get(rel).ok_or_else(denied)?,
            Some(result.candidates.remove(rel).ok_or_else(denied)?),
        )
    }
}
pub struct DockerRenderer {
    image: String,
}
impl DockerRenderer {
    pub fn pinned(image: &str) -> Result<Self> {
        super::super::Sandbox::local(image)?;
        Ok(Self {
            image: image.into(),
        })
    }
}
impl SandboxBackend for DockerRenderer {
    fn capabilities(&self) -> Result<Capabilities> {
        super::super::Sandbox::local(&self.image)?;
        Ok(Capabilities {
            provider: Provider::Docker,
            revision: self.image.clone(),
            isolated: true,
            commands: vec!["json-pretty-v1".into()],
            staged: true,
            shared: false,
            desktop: false,
            duplex: false,
            max_ms: 30000,
            max_bytes: 65536,
        })
    }
    fn accepts(&self, c: &Call) -> Result<()> {
        if !c.arguments.is_empty() {
            return Err(denied());
        }
        Ok(())
    }
    fn execute(&self, j: Dispatch<'_>, ctrl: &mut dyn ProcessControl) -> Result<(i32, Manifest)> {
        ctrl.check()?;
        let data = match &j.spec.view {
            View::Staged { inputs, outputs }
                if inputs.len() == 1
                    && outputs.len() == 1
                    && outputs.contains_key("report.json")
                    && j.call.stdin.is_empty() =>
            {
                j.input.get("input.json").ok_or_else(denied)?
            }
            View::ToolsOnly => &j.call.stdin,
            _ => return Err(denied()),
        };
        let g = Grant::issue(j.key, unix_time_ms() + j.spec.timeout_ms, &["sandbox"])?;
        let out = super::super::Sandbox::local(&self.image)?.format_json(
            j.key,
            &g,
            std::str::from_utf8(data).map_err(|_| denied())?,
            j.spec.max_output_bytes,
            j.spec.timeout_ms,
            || ctrl.check().is_ok(),
        )?;
        if j.input.is_empty() {
            ctrl.chunk(false, out.as_bytes())?;
            Ok((0, Manifest::new()))
        } else {
            Ok((0, [("report.json".into(), out.into_bytes())].into()))
        }
    }
}

/// An isolated TypeScript frontend. Only the SDK's bounded interpreter runs its output.
pub struct DockerTypescript(String);
impl DockerTypescript {
    pub fn pinned(image: &str) -> Result<Self> {
        super::super::Sandbox::local(image)?;
        Ok(Self(image.into()))
    }
}
impl SandboxBackend for DockerTypescript {
    fn capabilities(&self) -> Result<Capabilities> {
        super::super::Sandbox::local(&self.0)?;
        Ok(Capabilities {
            provider: Provider::Docker,
            revision: self.0.clone(),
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
    fn accepts(&self, c: &Call) -> Result<()> {
        if c.command != "typescript-v1" || !c.arguments.is_empty() || c.stdin.len() > 16384 {
            return Err(denied());
        }
        Ok(())
    }
    fn execute(&self, j: Dispatch<'_>, ctrl: &mut dyn ProcessControl) -> Result<(i32, Manifest)> {
        self.accepts(j.call)?;
        self.capabilities()?.validate(j.spec)?;
        if !matches!(j.spec.view, View::ToolsOnly)
            || !j.input.is_empty()
            || j.shared.is_some()
            || !j.spec.isolated
        {
            return Err(denied());
        }
        ctrl.check()?;
        let g = Grant::issue(j.key, unix_time_ms() + j.spec.timeout_ms, &["sandbox"])?;
        let text = super::super::Sandbox::local(&self.0)?.typescript(
            j.key,
            &g,
            std::str::from_utf8(&j.call.stdin).map_err(|_| denied())?,
            (j.spec.max_output_bytes, j.spec.timeout_ms),
            || ctrl.check().is_ok(),
        )?;
        ctrl.chunk(false, text.as_bytes())?;
        Ok((0, Manifest::new()))
    }
}
