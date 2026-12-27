//! Inline project declarations. Host authority is never serialized into Studio.
use crate::{
    Error, IdentityPolicy, Project, ProjectBuilder, Result, SandboxBuilder, WorkspaceDefinition,
    WorkspaceRuntime,
    authoring::Named,
    mounted::{self, Files, Filesystem, MemoryFilesystem, ReportLimits, WorkspaceSpec},
    settings::SecretString,
};
use std::sync::Arc;

/// An unqualified path mounts the workspace filesystem. A binding can override it.
pub struct WorkspaceMount {
    pub path: &'static str,
    pub filesystem: Option<Filesystem>,
}
impl From<&'static str> for WorkspaceMount {
    fn from(path: &'static str) -> Self {
        Self {
            path,
            filesystem: None,
        }
    }
}
impl WorkspaceMount {
    pub fn new(path: &'static str, filesystem: Filesystem) -> Self {
        Self {
            path,
            filesystem: Some(filesystem),
        }
    }
}

/// Inline workspace configuration for project! and register!.
pub struct Workspace {
    pub id: &'static str,
    pub filesystem: Filesystem,
    pub mounts: Vec<WorkspaceMount>,
    pub sandbox: Option<(&'static str, SandboxBuilder)>,
    pub runtime: Option<WorkspaceRuntime>,
    pub tools: Vec<Files>,
    pub max_files: usize,
    pub max_bytes: usize,
    pub max_requests: usize,
    pub ttl_ms: u64,
    pub lifetime: mounted::Lifetime,
    pub skills: mounted::Skills,
    pub search: Option<mounted::Search>,
    pub report: Option<ReportLimits>,
}
impl Default for Workspace {
    fn default() -> Self {
        let defaults = WorkspaceSpec::default();
        Self {
            id: "",
            filesystem: MemoryFilesystem::per_run(),
            mounts: vec![],
            sandbox: None,
            runtime: None,
            tools: defaults.tools,
            max_files: defaults.max_files,
            max_bytes: defaults.max_bytes,
            max_requests: defaults.max_requests,
            ttl_ms: defaults.ttl_ms,
            lifetime: defaults.lifetime,
            skills: defaults.skills,
            search: defaults.search,
            report: None,
        }
    }
}
impl ProjectBuilder {
    pub fn inline_workspace(self, w: Workspace) -> Result<Self> {
        let source = self.source;
        self.inline_workspace_from(w, source)
    }
    pub fn inline_workspace_from(
        self,
        mut w: Workspace,
        source: crate::ProjectSource,
    ) -> Result<Self> {
        if w.mounts.is_empty() {
            w.mounts.push("/".into());
        }
        let spec = WorkspaceSpec {
            mounts: w
                .mounts
                .into_iter()
                .map(|m| mounted::Mount {
                    path: m.path.into(),
                    filesystem: m.filesystem.unwrap_or_else(|| w.filesystem.clone()),
                })
                .collect(),
            tools: w.tools,
            max_files: w.max_files,
            max_bytes: w.max_bytes,
            max_requests: w.max_requests,
            ttl_ms: w.ttl_ms,
            lifetime: w.lifetime,
            skills: w.skills,
            search: w.search,
            report: w.report,
            ..Default::default()
        };
        spec.validate()?;
        let mut definition = WorkspaceDefinition::new(crate::Configured(spec));
        if let Some((name, sandbox)) = w.sandbox {
            definition = definition.sandbox(name, sandbox);
        }
        if let Some(runtime) = w.runtime {
            definition = definition.runtime(runtime);
        }
        Named::new(w.id, source, definition).select_workspace(self)
    }
    pub fn project_identity(mut self, identity: Identity) -> Result<Self> {
        if self.identity.replace(identity).is_some() {
            return Err(Error("duplicate project identity".into()));
        }
        Ok(self)
    }
}

/// Inbound caller verification and outbound agent credentials are independent.
#[derive(Default)]
pub struct Identity {
    pub callers: Option<fn() -> Result<IdentityPolicy>>,
    pub agents: Option<Arc<dyn AgentIdentity>>,
}
/// Implementations must reject unsupported delegation and never silently
/// substitute an autonomous credential for a delegated request.
pub trait AgentIdentity: Send + Sync {
    fn get_token(
        &self,
        agent_id: &str,
        subject_token: Option<&SecretString>,
    ) -> Result<SecretString>;
}
impl Project {
    /// Host-only credential lookup. Never pass tokens to the model or tool output.
    pub fn agent_token(
        &self,
        agent_id: &str,
        subject_token: Option<&SecretString>,
    ) -> Result<SecretString> {
        self.agent(agent_id)?;
        if subject_token.is_some_and(|s| s.expose().trim().is_empty()) {
            return Err(Error("empty subject token".into()));
        }
        let provider = self
            .identity
            .as_ref()
            .and_then(|i| i.agents.as_ref())
            .ok_or_else(|| Error("no agent identity provider configured".into()))?;
        let token = provider.get_token(agent_id, subject_token)?;
        if token.expose().trim().is_empty() {
            return Err(Error("empty agent token".into()));
        }
        Ok(token)
    }
}
