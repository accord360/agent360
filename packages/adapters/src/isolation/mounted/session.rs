//! One invocation's workspace. Handles borrow host authority and are never serialized.
use super::*;

pub struct WorkspaceSession<'a> {
    files: FileApi<'a>,
    sandbox: Option<SandboxApi<'a>>,
}

impl Lease {
    /// Resolve a caller once. The underlying lease still checks each operation.
    pub fn workspace<'a>(&'a self, scope: &'a Scope) -> Result<WorkspaceSession<'a>> {
        self.check(scope, "open")?;
        Ok(WorkspaceSession {
            files: FileApi { lease: self, scope },
            sandbox: None,
        })
    }
}

impl<'a> WorkspaceSession<'a> {
    pub fn list_skills(&self) -> Result<Vec<SkillInfo>> {
        self.files.lease.discover_skills(self.files.scope)
    }
    pub fn get_skill(&self, selector: &str) -> Result<SkillInfo> {
        self.files
            .lease
            .resolve_skill(self.files.scope, selector, &[])
    }
    pub fn activate_skill(&self, info: &SkillInfo, approval: &Grant) -> Result<SkillContent> {
        self.files
            .lease
            .activate_skill(self.files.scope, info, approval)
    }
    pub fn filesystem(&self) -> &FileApi<'a> {
        &self.files
    }

    /// Bind a host-selected provider and receipt store. No process starts here.
    pub fn with_sandbox(
        mut self,
        spec: SandboxSpec,
        backend: &'a dyn SandboxBackend,
        receipts: &'a dyn JobReceipts,
    ) -> Result<Self> {
        let FileApi { lease, scope } = self.files;
        lease.check_sandbox(scope, &spec)?;
        if self.sandbox.is_some()
            || !spec
                .commands
                .iter()
                .any(|c| lease.requested().commands.contains(c))
        {
            return Err(denied());
        }
        backend.capabilities()?.validate(&spec)?;
        self.sandbox = Some(SandboxApi {
            lease,
            scope,
            spec,
            backend,
            receipts,
        });
        Ok(self)
    }

    pub fn sandbox(&self) -> Result<&SandboxApi<'a>> {
        let sandbox = self
            .sandbox
            .as_ref()
            .ok_or_else(|| Error("sandbox_unavailable".into()))?;
        sandbox.lease.check(sandbox.scope, "execute")?;
        Ok(sandbox)
    }
}

/// Virtual paths only. A proposal has no effect until reviewed and applied.
pub struct FileApi<'a> {
    lease: &'a Lease,
    scope: &'a Scope,
}
impl FileApi<'_> {
    pub fn tools(&self) -> Result<Vec<Files>> {
        self.lease.file_tools(self.scope)
    }
    pub fn read_dir(&self, path: &str) -> Result<Vec<String>> {
        self.lease.list(self.scope, path)
    }
    pub fn read_file(&self, path: &str) -> Result<FileView> {
        self.lease.read(self.scope, path)
    }
    pub fn propose_write(
        &self,
        operation: &str,
        path: &str,
        data: impl Into<Vec<u8>>,
    ) -> Result<Patch> {
        self.lease
            .propose(self.scope, operation, path, Some(data.into()))
    }
    pub fn propose_delete(&self, operation: &str, path: &str) -> Result<Patch> {
        self.lease.propose(self.scope, operation, path, None)
    }
    pub fn apply(&self, approved: &Approved) -> Result<String> {
        self.lease.apply(self.scope, approved)
    }
    pub fn write_file(
        &self,
        operation: &str,
        path: &str,
        data: impl Into<Vec<u8>>,
        review: impl FnOnce(&Patch) -> bool,
    ) -> Result<String> {
        self.apply(&self.propose_write(operation, path, data)?.review(review)?)
    }
    pub fn delete_file(
        &self,
        operation: &str,
        path: &str,
        review: impl FnOnce(&Patch) -> bool,
    ) -> Result<String> {
        self.apply(&self.propose_delete(operation, path)?.review(review)?)
    }
}

pub struct SandboxApi<'a> {
    lease: &'a Lease,
    scope: &'a Scope,
    spec: SandboxSpec,
    backend: &'a dyn SandboxBackend,
    receipts: &'a dyn JobReceipts,
}

impl SandboxApi<'_> {
    pub fn prepare(&self, call: Call) -> Result<PreparedCommand<'_>> {
        let job = self
            .lease
            .prepare(self.scope, &self.spec, self.backend, call)?;
        Ok(PreparedCommand {
            job,
            scope: self.scope,
            receipts: self.receipts,
        })
    }

    /// Run a named command after the host approves the exact prepared digest.
    pub fn execute_command(
        &self,
        call: Call,
        authorize: impl FnOnce(&str) -> Result<Grant>,
    ) -> Result<JobResult> {
        let command = self.prepare(call)?;
        command.run(&authorize(command.digest())?)
    }
}

pub struct PreparedCommand<'a> {
    job: Job<'a>,
    scope: &'a Scope,
    receipts: &'a dyn JobReceipts,
}

impl PreparedCommand<'_> {
    pub fn digest(&self) -> &str {
        self.job.digest()
    }
    pub fn run(&self, grant: &Grant) -> Result<JobResult> {
        self.stream(grant, |_, _| {})
    }
    pub fn stream(&self, grant: &Grant, sink: impl FnMut(bool, &[u8])) -> Result<JobResult> {
        self.job.run(self.scope, grant, self.receipts, sink)
    }
    pub fn cancel(&self) -> Result<()> {
        self.job.cancel(self.scope)
    }
    pub fn reconcile(&self, grant: &Grant) -> Result<Option<JobResult>> {
        self.job.reconcile(self.scope, grant, self.receipts)
    }
    pub fn export(&self, grant: &Grant, relative: &str, operation: &str) -> Result<Patch> {
        self.job
            .export(self.scope, grant, self.receipts, relative, operation)
    }
}
