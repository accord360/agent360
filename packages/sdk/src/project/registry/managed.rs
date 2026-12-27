//! Project-owned host bindings. Only a borrowed view reaches an agent.
use super::*;
use crate::{isolation::Grant, mounted::*};
use std::path::PathBuf;

type Approval = fn(&Call, &str) -> bool;
struct Runner {
    backend: Box<dyn SandboxBackend>,
    receipts: Box<dyn JobReceipts>,
    approve: Approval,
}
pub struct WorkspaceRuntime {
    tenant: String,
    deployment: String,
    roots: BTreeMap<String, (PathBuf, String)>,
    runner: Option<Runner>,
    review_skill: Option<fn(&SkillInfo) -> bool>,
    deferred: Option<fn(WorkspaceRuntime) -> Result<WorkspaceRuntime>>,
}
impl WorkspaceRuntime {
    pub fn new(tenant: &str, deployment: &str) -> Self {
        Self {
            tenant: tenant.into(),
            deployment: deployment.into(),
            roots: Default::default(),
            runner: None,
            review_skill: None,
            deferred: None,
        }
    }
    /// Delay host filesystem access and executable pinning until the first
    /// command of an invocation. Identity always comes from the outer runtime.
    pub fn sandbox_on_demand(
        mut self,
        bind: fn(WorkspaceRuntime) -> Result<WorkspaceRuntime>,
    ) -> Self {
        self.deferred = Some(bind);
        self
    }
    pub fn review_skills(mut self, review: fn(&SkillInfo) -> bool) -> Self {
        self.review_skill = Some(review);
        self
    }
    pub fn local_files(mut self, binding: &str, path: impl Into<PathBuf>, revision: &str) -> Self {
        self.roots
            .insert(binding.into(), (path.into(), revision.into()));
        self
    }
    /// Use a host-pinned remote frontend with workspace receipts and approval.
    pub fn remote_typescript(
        mut self,
        backend: crate::RemoteTypescript,
        receipts: Box<dyn JobReceipts>,
        approve: Approval,
    ) -> Result<Self> {
        if self.runner.is_some() || self.deferred.is_some() {
            return Err(unavailable());
        }
        self.runner = Some(Runner {
            backend: Box::new(backend),
            receipts,
            approve,
        });
        Ok(self)
    }
    /// Bind the isolated TypeScript frontend to this workspace's reviewed command.
    pub fn typescript(
        mut self,
        image: &str,
        receipts: Box<dyn JobReceipts>,
        approve: Approval,
    ) -> Result<Self> {
        if self.runner.is_some() || self.deferred.is_some() {
            return Err(unavailable());
        }
        self.runner = Some(Runner {
            backend: Box::new(DockerTypescript::pinned(image)?),
            receipts,
            approve,
        });
        Ok(self)
    }
    /// Explicit single-operator opt-in. Use a private absolute state directory.
    #[cfg(unix)]
    pub fn trusted_local(
        mut self,
        state: &std::path::Path,
        commands: BTreeMap<String, CommandTemplate>,
        approve: Approval,
    ) -> Result<Self> {
        let receipts = PrivateReceipts::open(state)?;
        let scratch = state.join("scratch");
        use std::os::unix::fs::DirBuilderExt;
        if !scratch.exists() {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&scratch)
                .map_err(|_| Error("cannot create sandbox scratch directory".into()))?;
        }
        let backend = LocalSandbox::enable(Trust::SingleOperator, &scratch, commands)?;
        self.runner = Some(Runner {
            backend: Box::new(backend),
            receipts: Box::new(receipts),
            approve,
        });
        Ok(self)
    }
}
pub(super) struct OwnedWorkspace {
    sandbox: Option<&'static str>,
    runtime: Option<Arc<WorkspaceRuntime>>,
}
impl ProjectBuilder {
    pub(in crate::project) fn own_workspace(
        mut self,
        id: &str,
        sandbox: Option<&'static str>,
        runtime: Option<WorkspaceRuntime>,
    ) -> Result<Self> {
        if let Some(r) = &runtime
            && ((r.runner.is_some() || r.deferred.is_some()) != sandbox.is_some()
                || r.runner.is_some() && r.deferred.is_some())
        {
            return Err(unavailable());
        }
        if self
            .owned_workspaces
            .insert(
                id.into(),
                OwnedWorkspace {
                    sandbox,
                    runtime: runtime.map(Arc::new),
                },
            )
            .is_some()
        {
            return Err(Error(format!("duplicate workspace/{id}")));
        }
        Ok(self)
    }
    // Resolve after all named selections so declaration order cannot change access.
    pub(super) fn resolve_workspace_owners(&mut self) -> Result<()> {
        for (_, entry) in &mut self.declarations {
            let Definition::Agent(agent) = &mut entry.value else {
                continue;
            };
            for usage in &agent.sandbox_access {
                if let Some(id) = usage.workspace.strip_prefix("workspace/")
                    && self.owned_workspaces.contains_key(id)
                {
                    return Err(Error(format!("select workspace/{id} directly")));
                }
            }
            for (id, access) in std::mem::take(&mut agent.workspace_access) {
                let Some(owner) = self.owned_workspaces.get(&id) else {
                    agent.workspace_access.push((id, access));
                    continue;
                };
                if matches!(agent.handler, Some(agent::Handler::Workspace(..))) {
                    let runtime = owner.runtime.clone().ok_or_else(unavailable)?;
                    if self.runtimes.insert(agent.id.clone(), runtime).is_some() {
                        return Err(unavailable());
                    }
                }
                if access.commands.is_empty()
                    && !access.observe
                    && !access.inspect
                    && !access.interact
                {
                    agent.workspace_access.push((id, access));
                } else {
                    let sandbox = format!("sandbox/{}", owner.sandbox.ok_or_else(unavailable)?);
                    agent.resources.push(sandbox.clone());
                    agent
                        .sandbox_access
                        .push(crate::project::resources::AccessRequest {
                            step: None,
                            workspace: format!("workspace/{id}"),
                            sandbox: Some(sandbox),
                            access,
                        });
                }
            }
        }
        Ok(())
    }

    pub fn workspace_runtime(mut self, agent: &str, runtime: WorkspaceRuntime) -> Self {
        self.runtimes.insert(agent.into(), Arc::new(runtime));
        self
    }
}
pub struct RuntimeWorkspaceView<'a> {
    session: WorkspaceSession<'a>,
    review_skill: Option<fn(&SkillInfo) -> bool>,
    expires: u64,
    approve: Option<Approval>,
}
impl<'a> RuntimeWorkspaceView<'a> {
    pub fn list_skills(&self) -> Result<Vec<SkillInfo>> {
        self.session.list_skills()
    }
    pub fn get_skill(&self, selector: &str) -> Result<SkillInfo> {
        self.session.get_skill(selector)
    }
    pub fn activate_skill(&self, selector: &str) -> Result<SkillContent> {
        let info = self.get_skill(selector)?;
        if !self.review_skill.is_some_and(|review| review(&info)) {
            return Err(unavailable());
        }
        let grant = Grant::issue(&info.revision, self.expires, &["activate"])?;
        self.session.activate_skill(&info, &grant)
    }
    pub fn filesystem(&self) -> &FileApi<'a> {
        self.session.filesystem()
    }
    pub fn sandbox(&self) -> Result<AgentSandbox<'_>> {
        Ok(AgentSandbox {
            api: self.session.sandbox()?,
            expires: self.expires,
            approve: self.approve.ok_or_else(unavailable)?,
        })
    }
}
pub struct AgentSandbox<'a> {
    api: &'a SandboxApi<'a>,
    expires: u64,
    approve: Approval,
}
impl AgentSandbox<'_> {
    pub fn execute_command(&self, call: Call) -> Result<JobResult> {
        self.api.execute_command(call.clone(), |digest| {
            if !(self.approve)(&call, digest) {
                return Err(Error("command approval denied".into()));
            }
            Grant::issue(digest, self.expires, &["launch"])
        })
    }
}
fn unavailable() -> Error {
    Error("missing or ambiguous agent workspace binding".into())
}
pub(super) struct Placement {
    runtime: Arc<WorkspaceRuntime>,
    project: String,
    consumer: String,
    workspace: String,
    spec: WorkspaceSpec,
    sandbox: Option<SandboxSpec>,
    access: Requested,
}
impl Project {
    pub(super) fn validate_workspace_runtimes(&self) -> Result<()> {
        let mut count = 0;
        for built in &self.agents {
            let id = &built.agent.name;
            let agent = self.agent_config(id);
            if matches!(agent.handler, Some(agent::Handler::Workspace(..))) {
                let placement = self.agent_runtime(id, agent)?;
                if let (Some(spec), Some(runner)) = (&placement.sandbox, &placement.runtime.runner)
                {
                    runner.backend.capabilities()?.validate(spec)?;
                }
                for m in &placement.spec.mounts {
                    if !placement.access.mounts.is_empty()
                        && !placement.access.mounts.contains(&m.path)
                    {
                        continue;
                    }
                    match m.filesystem.kind {
                        Backend::Memory => (),
                        Backend::Local
                            if placement.runtime.roots.contains_key(&m.filesystem.binding) => {}
                        _ => {
                            return Err(Error(format!(
                                "missing filesystem binding for {id} at {}",
                                m.path
                            )));
                        }
                    }
                }
                count += 1;
            }
        }
        if self.runtimes.len() != count {
            return Err(Error(
                "workspace runtime requires a matching agent handler".into(),
            ));
        }
        Ok(())
    }
    pub(super) fn agent_runtime(&self, id: &str, a: &ProjectAgent) -> Result<Placement> {
        let runtime = self.runtimes.get(id).ok_or_else(unavailable)?.clone();
        let (workspace, access, sandbox) = match (&a.workspace_access[..], &a.sandbox_access[..]) {
            ([(key, access)], []) => (key.clone(), access.clone(), None),
            ([], [usage]) => {
                let key = usage
                    .sandbox
                    .as_deref()
                    .and_then(|s| s.strip_prefix("sandbox/"))
                    .ok_or_else(unavailable)?;
                let spec = self.sandbox_spec(key)?;
                (spec.workspace.clone(), usage.access.clone(), Some(spec))
            }
            _ => return Err(unavailable()),
        };
        if sandbox.is_some() && runtime.runner.is_none() && runtime.deferred.is_none()
            || runtime.runner.is_some() && runtime.deferred.is_some()
        {
            return Err(unavailable());
        }
        Ok(Placement {
            runtime,
            project: self.id.clone(),
            consumer: format!("agent/{id}"),
            spec: self.workspace_spec(&workspace)?,
            workspace,
            sandbox,
            access,
        })
    }
}
impl Placement {
    pub(super) fn invoke(
        &self,
        input: String,
        ctx: &AgentContext<'_>,
        handler: agent::WorkspaceMessage,
    ) -> Result<String> {
        let i = ctx.invocation;
        let scope = crate::mounted::Scope {
            tenant: self.runtime.tenant.clone(),
            deployment: self.runtime.deployment.clone(),
            project: self.project.clone(),
            consumer: self.consumer.clone(),
            subject: i
                .user_id
                .clone()
                .ok_or_else(|| Error("workspace requires a verified user".into()))?,
            system: false,
            run: i.run_id.clone(),
            thread: i.conversation.clone(),
        };
        let owner = scope.authority(&self.workspace, &self.spec, &self.access)?;
        let expires = unix_time_ms()
            .saturating_add(self.spec.ttl_ms)
            .min(i.deadline_unix_ms.unwrap_or(u64::MAX));
        let mut bindings = crate::mounted::Bindings::new();
        let mut ops = vec!["open".to_string()];
        for m in &self.spec.mounts {
            if !self.access.mounts.is_empty() && !self.access.mounts.contains(&m.path) {
                continue;
            }
            ops.push(format!("mount:{}", m.path));
            if m.filesystem.kind == Backend::Local {
                let key = &m.filesystem.binding;
                let (path, rev) = self.runtime.roots.get(key).ok_or_else(unavailable)?;
                bindings.insert(
                    key.clone(),
                    LocalFilesystem::rooted(
                        &scope,
                        &self.workspace,
                        &self.spec,
                        &m.path,
                        path,
                        rev,
                    )?,
                );
            }
        }
        if !self.access.skills.is_empty() {
            ops.push("skill".into());
        }
        ops.extend(self.access.files.iter().map(|f| f.permission().to_owned()));
        if self.sandbox.is_some() {
            ops.push("execute".into())
        }
        let grant = Grant::issue(
            &owner,
            expires,
            &ops.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
        let mut lease = Lease::open(
            &scope,
            &self.workspace,
            &self.spec,
            self.access.clone(),
            grant,
            &bindings,
            None,
        )?;
        let mut session = lease.workspace(&scope)?;
        let mut approve = None;
        let bound;
        if let Some(spec) = &self.sandbox {
            bound = self
                .runtime
                .deferred
                .map(|bind| {
                    bind(WorkspaceRuntime::new(
                        &self.runtime.tenant,
                        &self.runtime.deployment,
                    ))
                })
                .transpose()?;
            let r = bound
                .as_ref()
                .unwrap_or(&self.runtime)
                .runner
                .as_ref()
                .ok_or_else(unavailable)?;
            session =
                session.with_sandbox(spec.clone(), r.backend.as_ref(), r.receipts.as_ref())?;
            approve = Some(r.approve);
        }
        let result = handler(
            input,
            ctx,
            &RuntimeWorkspaceView {
                review_skill: self.runtime.review_skill,
                session,
                expires,
                approve,
            },
        );
        lease.close()?;
        result
    }
}
