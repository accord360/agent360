//! Preserve the existing JSON renderer literals as version-one contracts.
use super::{RuntimeWorkspace, Sandbox};
use crate::isolation::mounted::*;
use std::collections::BTreeMap;
impl From<RuntimeWorkspace> for WorkspaceSpec {
    fn from(v: RuntimeWorkspace) -> Self {
        Self {
            report: Some(ReportLimits {
                input: v.max_input_bytes,
                output: v.max_output_bytes,
            }),
            mounts: vec![Mount {
                path: "/".into(),
                filesystem: MemoryFilesystem::per_run()
                    .read_only()
                    .limit_bytes(v.max_input_bytes.saturating_add(v.max_output_bytes)),
            }],
            ttl_ms: v.ttl_ms,
            max_files: 2,
            tools: vec![Files::Read],
            ..Self::default()
        }
    }
}
impl From<Sandbox> for SandboxSpec {
    fn from(s: Sandbox) -> Self {
        Self {
            workspace: s.workspace.into(),
            view: View::Staged {
                inputs: BTreeMap::from([("input.json".into(), "/input.json".into())]),
                outputs: BTreeMap::from([("report.json".into(), "/report.json".into())]),
            },
            timeout_ms: s.timeout_ms,
            isolated: !s.network,
            commands: vec![s.renderer.into()],
            ..Self::new(Provider::Docker, "renderer")
        }
    }
}

use super::{
    Project, ProjectBuilder, ProjectResource, ProjectSource, registry::Definition,
    resources::Binding,
};
use crate::{Error, Result, authoring::Named};
use serde_json::json;
use std::time::Duration;

pub trait Configurable {
    type Settings;
}
impl Configurable for RuntimeWorkspace {
    type Settings = WorkspaceSpec;
}
impl Configurable for Sandbox {
    type Settings = SandboxSpec;
}
pub struct Configured<T: Configurable>(pub T::Settings);

impl RuntimeWorkspace {
    pub fn builder() -> WorkspaceBuilder {
        WorkspaceBuilder(WorkspaceSpec::default())
    }
}
pub struct WorkspaceBuilder(WorkspaceSpec);
impl WorkspaceBuilder {
    pub fn report_files(self, input: usize, output: usize) -> Self {
        let mut w = self
            .mount(
                "/",
                MemoryFilesystem::per_run()
                    .read_only()
                    .limit_bytes(input.saturating_add(output)),
            )
            .tools([Files::Read]);
        w.0.max_files = 2;
        w.0.report = Some(ReportLimits { input, output });
        w
    }
    /// Mount a single filesystem at the workspace root. For multiple
    /// disjoint filesystems use explicit virtual paths with `mount`.
    pub fn filesystem(self, filesystem: Filesystem) -> Self {
        self.mount("/", filesystem)
    }
    pub fn mount(mut self, path: &str, filesystem: Filesystem) -> Self {
        self.0.mounts.push(Mount {
            path: path.into(),
            filesystem,
        });
        self
    }
    pub fn tools(mut self, ops: impl IntoIterator<Item = Files>) -> Self {
        self.0.tools.extend(ops);
        self
    }
    pub fn skills(mut self, skills: Skills) -> Self {
        self.0.skills = skills;
        self
    }
    pub fn search(mut self, s: Search) -> Self {
        self.0.search = Some(s);
        self
    }
    pub fn lifetime(mut self, lifetime: Lifetime, ttl: Duration) -> Self {
        self.0.lifetime = lifetime;
        self.0.ttl_ms = ttl.as_millis().try_into().unwrap_or(u64::MAX);
        self
    }
    pub fn limits(mut self, files: usize, bytes: usize, requests: usize) -> Self {
        self.0.max_files = files;
        self.0.max_bytes = bytes;
        self.0.max_requests = requests;
        self
    }
    pub fn build(self) -> Result<Configured<RuntimeWorkspace>> {
        self.0.validate()?;
        Ok(Configured(self.0))
    }
}
impl Sandbox {
    pub fn builder(spec: SandboxSpec) -> SandboxBuilder {
        SandboxBuilder(spec, false)
    }
}
pub struct SandboxBuilder(SandboxSpec, bool);
impl SandboxBuilder {
    pub fn workspace(mut self, id: &str) -> Self {
        self.0.workspace = id.into();
        self
    }
    pub fn timeout(mut self, t: Duration) -> Self {
        self.0.timeout_ms = t.as_millis().try_into().unwrap_or(u64::MAX);
        self
    }
    pub fn max_output_bytes(mut self, n: usize) -> Self {
        self.0.max_output_bytes = n;
        self
    }
    pub fn share(mut self, root: &str) -> Self {
        self.1 |= self.0.view != View::ToolsOnly;
        self.0.view = View::Shared { root: root.into() };
        self
    }
    fn bridge(mut self, input: bool, rel: &str, path: &str) -> Self {
        if self.0.view == View::ToolsOnly {
            self.0.view = View::Staged {
                inputs: Default::default(),
                outputs: Default::default(),
            }
        }
        if let View::Staged { inputs, outputs } = &mut self.0.view {
            let map = if input { inputs } else { outputs };
            self.1 |= map.insert(rel.into(), path.into()).is_some();
        } else {
            self.1 = true
        }
        self
    }
    pub fn stage_input(self, src: &str, rel: &str) -> Self {
        self.bridge(true, rel, src)
    }
    pub fn capture_output(self, rel: &str, dest: &str) -> Self {
        self.bridge(false, rel, dest)
    }
    pub fn build(self) -> Result<Configured<Sandbox>> {
        if self.1 || self.0.workspace.is_empty() {
            return Err(Error("invalid execution view".into()));
        }
        Ok(Configured(self.0))
    }
}
/// One workspace owns its mount table, optional command sandbox and host bindings.
/// The project still indexes the sandbox separately for policy and review.
pub struct WorkspaceDefinition {
    files: Configured<RuntimeWorkspace>,
    sandbox: Option<(&'static str, SandboxBuilder, Option<ProjectSource>)>,
    runtime: Option<crate::WorkspaceRuntime>,
}
impl WorkspaceDefinition {
    pub fn new(files: Configured<RuntimeWorkspace>) -> Self {
        Self {
            files,
            sandbox: None,
            runtime: None,
        }
    }
    pub fn sandbox(mut self, id: &'static str, sandbox: SandboxBuilder) -> Self {
        self.sandbox = Some((id, sandbox, None));
        self
    }
    pub fn named_sandbox(mut self, sandbox: Named<Configured<Sandbox>>) -> Self {
        self.sandbox = Some((
            sandbox.name,
            SandboxBuilder(sandbox.value.0, false),
            Some(sandbox.source),
        ));
        self
    }
    pub fn runtime(mut self, runtime: crate::WorkspaceRuntime) -> Self {
        self.runtime = Some(runtime);
        self
    }
}
impl Named<WorkspaceDefinition> {
    pub fn select_workspace(self, b: ProjectBuilder) -> Result<ProjectBuilder> {
        let WorkspaceDefinition {
            files,
            sandbox,
            runtime,
        } = self.value;
        let mut b = b.mounted_workspace(self.name, files, self.source);
        let mut runner = None;
        if let Some((id, builder, owner)) = sandbox {
            if !builder.0.workspace.is_empty() && builder.0.workspace != self.name {
                return Err(Error("sandbox belongs to a different workspace".into()));
            }
            b = b.execution_sandbox(
                id,
                builder.workspace(self.name).build()?,
                owner.unwrap_or(self.source),
            );
            runner = Some(id);
        }
        b.own_workspace(self.name, runner, runtime)
    }
}
impl Named<Configured<RuntimeWorkspace>> {
    pub fn select_workspace(self, b: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(b.mounted_workspace(self.name, self.value, self.source))
    }
}
impl Named<Configured<Sandbox>> {
    pub fn select_sandbox(self, b: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(b.execution_sandbox(self.name, self.value, self.source))
    }
}
impl ProjectBuilder {
    pub fn mounted_workspace(
        self,
        name: &str,
        w: Configured<RuntimeWorkspace>,
        source: ProjectSource,
    ) -> Self {
        let mut r = ProjectResource::new(
            "workspace",
            name,
            source,
            json!({"type":"object","workspace":w.0}),
        )
        .read_only("Workspace changes require review");
        let mut fields = json!({"workspace":{"const":w.0},"revision":{"const":w.0.revision().ok()},"ttl_ms":{"const":w.0.ttl_ms}});
        if let Some(l) = &w.0.report {
            fields["input"] = json!({"const":"input.json"});
            fields["output"] = json!({"const":"report.json"});
            fields["max_input_bytes"] = json!({"const":l.input});
            fields["max_output_bytes"] = json!({"const":l.output});
        }
        r.schema = json!({"type":"object","properties":fields});
        r.binding = Some(Binding::Mounted(Box::new(w.0)));
        self.resource(r)
    }
    pub fn execution_sandbox(
        self,
        name: &str,
        s: Configured<Sandbox>,
        source: ProjectSource,
    ) -> Self {
        let mut r = ProjectResource::new(
            "sandbox",
            name,
            source,
            json!({"type":"object","sandbox":s.0}),
        )
        .requires("workspace", &s.0.workspace)
        .read_only("Sandbox changes require review");
        r.schema = json!({"type":"object","properties":{"sandbox":{"const":s.0},"revision":{"const":s.0.revision().ok()},"timeout_ms":{"const":s.0.timeout_ms},"network":{"const":if s.0.isolated{Some(false)}else{None}}}});
        r.binding = Some(Binding::Execution(Box::new(s.0)));
        self.resource(r)
    }
}
impl Project {
    fn mounted_binding(&self, name: &str) -> Result<&Binding> {
        self.declarations
            .get(name)
            .and_then(|d| match &d.value {
                Definition::Resource(r) => r.binding.as_ref(),
                _ => None,
            })
            .ok_or_else(|| Error("missing mounted resource".into()))
    }
    pub fn workspace_spec(&self, id: &str) -> Result<WorkspaceSpec> {
        match self.mounted_binding(&format!("workspace/{id}"))? {
            Binding::Mounted(w) => Ok(*w.clone()),
            Binding::Workspace(w) => Ok((*w).into()),
            _ => Err(Error("expected workspace".into())),
        }
    }
    pub fn sandbox_spec(&self, id: &str) -> Result<SandboxSpec> {
        match self.mounted_binding(&format!("sandbox/{id}"))? {
            Binding::Execution(s) => Ok(*s.clone()),
            Binding::Sandbox(s) => Ok((*s).into()),
            _ => Err(Error("expected sandbox".into())),
        }
    }
}

impl Project {
    pub fn agent_sandbox(&self, agent: &str, id: &str) -> Result<Requested> {
        let key = format!("sandbox/{id}");
        if let Some(Definition::Agent(a)) = self
            .declarations
            .get(&format!("agent/{agent}"))
            .map(|v| &v.value)
            && let Some(view) = a
                .sandbox_access
                .iter()
                .find(|u| u.sandbox.as_ref() == Some(&key))
        {
            return Ok(view.access.clone());
        }
        Err(Error("unbound agent sandbox".into()))
    }
    pub fn agent_files(&self, agent: &str, id: &str) -> Result<Requested> {
        if let Some(Definition::Agent(a)) = self
            .declarations
            .get(&format!("agent/{agent}"))
            .map(|v| &v.value)
            && let Some((_, access)) = a.workspace_access.iter().find(|(key, _)| key == id)
        {
            access.validate(&self.workspace_spec(id)?)?;
            return Ok(access.clone());
        }
        Err(Error("unbound workspace".into()))
    }
}

/// Retrieve the reviewed request for one placement. The host must still authorize each operation.
impl Project {
    pub fn step_access(
        &self,
        workflow: &str,
        step: &str,
        workspace: &str,
        sandbox: Option<&str>,
    ) -> Result<Requested> {
        let missing = || Error("unbound workspace placement".into());
        let owner = format!("workflow/{workflow}");
        let key = format!("workspace/{workspace}");
        let target = sandbox.map(|id| format!("sandbox/{id}"));
        let mut files = None;
        let mut commands = vec![];
        for u in self
            .workspace_usage
            .get(&owner)
            .ok_or_else(missing)?
            .iter()
            .filter(|u| u.workspace == key && u.step.as_deref() == Some(step))
        {
            if u.sandbox.is_none() {
                if files.replace(u.access.clone()).is_some() {
                    return Err(Error("ambiguous file access".into()));
                }
            } else if u.sandbox == target {
                commands.extend(u.access.commands.iter().cloned());
                if (!u.access.files.is_empty() || u.access.observe || u.access.inspect)
                    && files.replace(u.access.clone()).is_some()
                {
                    return Err(missing());
                }
            }
        }
        if commands.is_empty()
            && (files.is_none()
                || target.is_some() && !files.as_ref().is_some_and(|f| f.observe || f.inspect))
        {
            return Err(missing());
        }
        let mut request = files.unwrap_or_default();
        request.commands = commands;
        let w = self.workspace_spec(workspace)?;
        request.validate(&w)?;
        if let Some(id) = sandbox {
            super::resources::AccessRequest {
                step: Some(step.into()),
                workspace: key,
                sandbox: target,
                access: request.clone(),
            }
            .validate(&w, &self.sandbox_spec(id)?)?;
        }
        Ok(request)
    }
}
