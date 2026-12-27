//! Typed project resources, storage and isolated rendering.
mod data;
use super::registry::{Declaration, Definition};
use crate::{
    Error, Graph, Invocation, JsonSchema, ProjectBuilder, ProjectResource, ProjectSource, Result,
    isolation::{Artifact, Grant, Workspace},
    unix_time_ms,
};
pub use data::*;
use serde_json::{Value, json};
use std::{any::TypeId, collections::BTreeSet, marker::PhantomData, time::Instant};

/// A project-owned row contract. Only the structural schema is exported.
pub struct ProjectTable<T> {
    pub(crate) id: String,
    parent: Option<(String, TypeId)>,
    row: PhantomData<fn() -> T>,
}
impl<T> ProjectTable<T> {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            parent: None,
            row: PhantomData,
        }
    }
    pub fn belongs_to<P: 'static>(mut self, parent: &str) -> Self {
        self.parent = Some((format!("table/{parent}"), TypeId::of::<P>()));
        self
    }
}

/// Fixed virtual mounts. The fixture has no host filesystem or remote mount option.
#[derive(Clone, Copy)]
pub struct RuntimeWorkspace {
    pub id: &'static str,
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
    pub ttl_ms: u64,
}

/// Only the built-in JSON formatter is supported by the offline adapter.
#[derive(Clone, Copy)]
pub struct Sandbox {
    pub id: &'static str,
    pub workspace: &'static str,
    pub renderer: &'static str,
    pub timeout_ms: u64,
    pub network: bool,
}

use crate::mounted::{Requested, SandboxSpec, WorkspaceSpec};
pub(super) enum Binding {
    Mounted(Box<WorkspaceSpec>),
    Execution(Box<SandboxSpec>),
    Table(TypeId, Option<(String, TypeId)>),
    Workspace(RuntimeWorkspace),
    Sandbox(Sandbox),
}

pub(super) type Factory = Box<dyn FnOnce(&mut ProjectBindings<'_>) -> Result<Graph>>;

impl ProjectBuilder {
    pub fn table<T: JsonSchema + 'static>(
        self,
        table: ProjectTable<T>,
        source: ProjectSource,
    ) -> Self {
        let mut r =
            ProjectResource::new("table", &table.id, source, json!(schemars::schema_for!(T)))
                .writer(crate::SourceWriter::Rust);
        if let Some((key, _)) = &table.parent {
            r.references.push(key.clone());
        }
        r.binding = Some(Binding::Table(TypeId::of::<T>(), table.parent));
        self.resource(r)
    }
    pub fn workspace(self, ws: RuntimeWorkspace, source: ProjectSource) -> Self {
        let mut r = ProjectResource::new("workspace", ws.id, source, json!({}))
            .read_only("Workspace limits require adapter review");
        r.schema = json!({"type":"object","properties":{
            "input":{"const":"input.json"},"output":{"const":"report.json"},
            "max_input_bytes":{"const":ws.max_input_bytes},"max_output_bytes":{"const":ws.max_output_bytes},
            "ttl_ms":{"const":ws.ttl_ms}}});
        r.binding = Some(Binding::Workspace(ws));
        self.resource(r)
    }
    pub fn sandbox(self, policy: Sandbox, source: ProjectSource) -> Self {
        let mut r = ProjectResource::new("sandbox", policy.id, source, json!({}))
            .requires("workspace", policy.workspace)
            .read_only("Sandbox capabilities require security review");
        r.schema = json!({"type":"object","properties":{
            "renderer":{"const":policy.renderer},"network":{"const":policy.network},
            "timeout_ms":{"const":policy.timeout_ms}}});
        r.binding = Some(Binding::Sandbox(policy));
        self.resource(r)
    }

    /// Resolve typed handles during validation, recording exactly the resources requested.
    pub fn resource_workflow(
        mut self,
        factory: impl FnOnce(&mut ProjectBindings<'_>) -> Result<Graph> + 'static,
        source: ProjectSource,
    ) -> Self {
        self.factories.push((Box::new(factory), source));
        self
    }
}

#[derive(Clone, serde::Serialize)]
pub(super) struct AccessRequest {
    pub step: Option<String>,
    pub workspace: String,
    pub sandbox: Option<String>,
    pub access: Requested,
}
impl AccessRequest {
    pub(super) fn validate(&self, w: &WorkspaceSpec, d: &SandboxSpec) -> Result<()> {
        let r = &self.access;
        r.validate(w)?;
        d.validate(w)?;
        let visible = |path: &str| {
            r.mounts.is_empty()
                || r.mounts.iter().any(|m| {
                    path == m
                        || m == "/"
                        || path.strip_prefix(m).is_some_and(|p| p.starts_with('/'))
                })
        };
        if self.workspace != format!("workspace/{}", d.workspace)
            || r.commands.iter().any(|id| !d.commands.contains(id))
            || r.interact && !r.observe
            || r.observe && !d.desktop
            || r.inspect
                && (d.lsp.is_none()
                    || !matches!(&d.view, crate::mounted::View::Shared { .. })
                    || !r.files.contains(&crate::mounted::Files::List))
            || r.commands.is_empty() && !r.observe && !r.inspect
            || match &d.view {
                crate::mounted::View::ToolsOnly => false,
                crate::mounted::View::Shared { root } => {
                    !visible(root) || !r.files.contains(&crate::mounted::Files::Read)
                }
                crate::mounted::View::Staged { inputs, .. } => {
                    !inputs.is_empty()
                        && (!r.files.contains(&crate::mounted::Files::Read)
                            || !inputs.values().all(|p| visible(p)))
                }
            }
        {
            return Err(Error("incompatible Sandbox access".into()));
        }
        Ok(())
    }
}
/// Scoped to one build. An untyped extension with the same name cannot issue a handle.
pub struct ProjectBindings<'a> {
    project: &'a str,
    pub(super) definitions: &'a [(String, Declaration)],
    used: BTreeSet<String>,
    pub(super) usages: Vec<AccessRequest>,
    pub(super) scope: std::sync::Arc<()>,
    pub(super) review: bool,
    pub(super) setup: Vec<Box<dyn FnOnce() -> Result<()>>>,
}
impl<'a> ProjectBindings<'a> {
    pub(super) fn new(project: &'a str, definitions: &'a [(String, Declaration)]) -> Self {
        Self {
            project,
            definitions,
            used: BTreeSet::new(),
            usages: vec![],
            scope: std::sync::Arc::new(()),
            review: false,
            setup: vec![],
        }
    }
    /// A deployment may require additional review, never remove an authored one.
    pub fn review_required(&self) -> bool {
        self.review
    }
    /// Schedule validated runtime initialization. Source discovery never repeats it.
    pub fn after_validation(&mut self, setup: impl FnOnce() -> Result<()> + 'static) {
        self.setup.push(Box::new(setup));
    }
    pub(crate) fn require_step(&mut self, name: &str) -> Result<()> {
        let key = format!("step-definition/{name}");
        if !self
            .definitions
            .iter()
            .any(|(k, v)| k == &key && matches!(&v.value, Definition::Step(_, true)))
        {
            return Err(Error(format!("missing selected step: {name}")));
        }
        self.used.insert(key);
        Ok(())
    }
    pub(super) fn references(self) -> Vec<String> {
        self.used.into_iter().collect()
    }

    fn lookup(&self, key: &str) -> Result<&Binding> {
        self.definitions
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, d)| match &d.value {
                Definition::Resource(r) => r.binding.as_ref(),
                _ => None,
            })
            .ok_or_else(|| Error(format!("missing typed resource {key}")))
    }
    pub(super) fn validate(&self) -> Result<()> {
        for (key, d) in self.definitions {
            let Definition::Resource(r) = &d.value else {
                continue;
            };
            let Some(binding) = &r.binding else { continue };
            let valid = match binding {
                Binding::Table(_, parent) => {
                    let compatible = match parent {
                        Some((target, ty)) => {
                            target != key
                                && matches!(self.lookup(target)?, Binding::Table(t,_) if t==ty)
                        }
                        None => true,
                    };
                    compatible && r.schema["type"] == "object" && r.schema["properties"].is_object()
                }
                Binding::Mounted(ws) => ws.validate().is_ok(),
                Binding::Execution(s) => {
                    matches!(self.lookup(&format!("workspace/{}",s.workspace))?,Binding::Mounted(w) if s.validate(w).is_ok())
                }
                Binding::Workspace(w) => {
                    (1..=65536).contains(&w.max_input_bytes)
                        && (1..=65536).contains(&w.max_output_bytes)
                        && (1..=86_400_000).contains(&w.ttl_ms)
                }
                Binding::Sandbox(s) => {
                    !s.network
                        && s.renderer == "json-pretty-v1"
                        && (1..=30_000).contains(&s.timeout_ms)
                        && matches!(self.lookup(&format!("workspace/{}",s.workspace))?, Binding::Workspace(w) if s.timeout_ms<=w.ttl_ms)
                }
            };
            if !valid {
                return Err(Error(format!("unsupported or incompatible resource {key}")));
            }
        }
        Ok(())
    }
    pub fn table<T: 'static>(&mut self, id: &str) -> Result<TableHandle<T>> {
        let key = format!("table/{id}");
        let Binding::Table(ty, parent) = self.lookup(&key)? else {
            return Err(denied());
        };
        let parent = parent.as_ref().map(|(key, _)| key.clone());
        if *ty != TypeId::of::<T>() {
            return Err(Error(format!("incompatible row type for {key}")));
        }
        self.used.insert(key);
        Ok(TableHandle {
            parent,
            project: self.project.into(),
            id: id.into(),
            row: PhantomData,
        })
    }
    pub fn files(&mut self, id: &str, access: Requested) -> Result<WorkspaceSpec> {
        let key = format!("workspace/{id}");
        let Binding::Mounted(w) = self.lookup(&key)? else {
            return Err(denied());
        };
        access.validate(w)?;
        if !access.commands.is_empty() || access.observe || access.interact || access.inspect {
            return Err(Error(
                "file access cannot select a Sandbox operation".into(),
            ));
        }
        let w = *w.clone();
        self.used.insert(key.clone());
        self.usages.push(AccessRequest {
            step: None,
            workspace: key,
            sandbox: None,
            access,
        });
        Ok(w)
    }
    pub fn command(&mut self, id: &str, workspace: &str, name: &str) -> Result<SandboxSpec> {
        let key = format!("sandbox/{id}");
        let Binding::Execution(s) = self.lookup(&key)? else {
            return Err(denied());
        };
        if s.workspace != workspace || !s.commands.iter().any(|n| n == name) {
            return Err(denied());
        }
        let s = *s.clone();
        self.usages.push(AccessRequest {
            step: None,
            workspace: format!("workspace/{workspace}"),
            sandbox: Some(key.clone()),
            access: Requested::default().command(name),
        });
        self.used.insert(key);
        self.used.insert(format!("workspace/{workspace}"));
        Ok(s)
    }
    pub fn files_for(&mut self, step: &str, id: &str, r: Requested) -> Result<WorkspaceSpec> {
        let w = self.files(id, r)?;
        self.usages.last_mut().ok_or_else(denied)?.step = Some(step.into());
        Ok(w)
    }
    pub fn sandbox_for(
        &mut self,
        step: &str,
        id: &str,
        workspace: &str,
        access: Requested,
    ) -> Result<SandboxSpec> {
        let key = format!("sandbox/{id}");
        let usage = AccessRequest {
            step: Some(step.into()),
            workspace: format!("workspace/{workspace}"),
            sandbox: Some(key.clone()),
            access,
        };
        let (Binding::Execution(d), Binding::Mounted(w)) =
            (self.lookup(&key)?, self.lookup(&usage.workspace)?)
        else {
            return Err(denied());
        };
        usage.validate(w, d)?;
        let spec = *d.clone();
        self.used.insert(key);
        self.used.insert(usage.workspace.clone());
        self.usages.push(usage);
        Ok(spec)
    }
    pub fn command_for(
        &mut self,
        step: &str,
        id: &str,
        workspace: &str,
        command: &str,
    ) -> Result<SandboxSpec> {
        let d = self.command(id, workspace, command)?;
        self.usages.last_mut().ok_or_else(denied)?.step = Some(step.into());
        Ok(d)
    }
    pub fn report_workspace(&mut self, id: &'static str) -> Result<WorkspaceHandle> {
        let key = format!("workspace/{id}");
        let Binding::Mounted(w) = self.lookup(&key)? else {
            return self.workspace(id);
        };
        let r = w.report.as_ref().ok_or_else(denied)?;
        let limits = RuntimeWorkspace {
            id,
            max_input_bytes: r.input,
            max_output_bytes: r.output,
            ttl_ms: w.ttl_ms,
        };
        if **w != WorkspaceSpec::from(limits) {
            return Err(denied());
        }
        self.used.insert(key);
        Ok(WorkspaceHandle {
            scope: self.scope.clone(),
            project: self.project.into(),
            limits,
        })
    }
    pub fn renderer_for(
        &mut self,
        step: &str,
        id: &'static str,
        ws: &WorkspaceHandle,
    ) -> Result<SandboxHandle> {
        let key = format!("sandbox/{id}");
        let Binding::Execution(d) = self.lookup(&key)? else {
            return self.sandbox(id, ws);
        };
        let policy = Sandbox {
            id,
            workspace: ws.limits.id,
            renderer: "json-pretty-v1",
            network: false,
            timeout_ms: d.timeout_ms,
        };
        let mut expected = SandboxSpec::from(policy);
        expected.max_output_bytes = ws.limits.max_output_bytes;
        if !std::sync::Arc::ptr_eq(&ws.scope, &self.scope)
            || ws.project != self.project
            || **d != expected
        {
            return Err(Error("unsupported or incompatible report sandbox".into()));
        }
        let checked = self.report_workspace(policy.workspace)?;
        self.command_for(step, id, policy.workspace, policy.renderer)?;
        self.usages
            .last_mut()
            .ok_or_else(denied)?
            .access
            .files
            .push(crate::mounted::Files::Read);
        Ok(SandboxHandle {
            workspace: checked,
            policy,
        })
    }
    pub fn workspace(&mut self, id: &str) -> Result<WorkspaceHandle> {
        let key = format!("workspace/{id}");
        let Binding::Workspace(ws) = *self.lookup(&key)? else {
            return Err(denied());
        };
        self.used.insert(key);
        Ok(WorkspaceHandle {
            scope: self.scope.clone(),
            project: self.project.into(),
            limits: ws,
        })
    }
    pub fn sandbox(&mut self, id: &str, workspace: &WorkspaceHandle) -> Result<SandboxHandle> {
        let key = format!("sandbox/{id}");
        let Binding::Sandbox(policy) = *self.lookup(&key)? else {
            return Err(denied());
        };
        if !std::sync::Arc::ptr_eq(&self.scope, &workspace.scope)
            || workspace.project != self.project
            || policy.workspace != workspace.limits.id
        {
            return Err(Error(format!("incompatible workspace for {key}")));
        }
        let checked = self.workspace(policy.workspace)?;
        self.used.insert(key);
        Ok(SandboxHandle {
            workspace: checked,
            policy,
        })
    }
}

fn denied() -> Error {
    Error("offline resource unavailable or access denied".into())
}
pub fn new_row_id() -> String {
    opaque_id()
}
fn opaque_id() -> String {
    agent360_core::telemetry::TraceContext::fresh().trace_id
}

#[derive(PartialEq, Eq)]
struct Owner {
    application: String,
    caller: String,
    user: Option<String>,
}
impl Owner {
    fn check(project: &str, ctx: &Invocation) -> Result<Self> {
        ctx.check_control()?;
        if ctx.application != project
            || ctx.caller.trim().is_empty()
            || ctx.user_id.as_ref().is_some_and(|s| s.trim().is_empty())
        {
            return Err(denied());
        }
        Ok(Self {
            application: project.into(),
            caller: ctx.caller.clone(),
            user: ctx.user_id.clone(),
        })
    }
}

/// Stage a scoped record. The caller commits related rows together in its operation store.
pub struct TableHandle<T> {
    parent: Option<String>,
    project: String,
    id: String,
    row: PhantomData<fn() -> T>,
}
pub struct TableRow<T> {
    owner: Owner,
    table: String,
    value: T,
}
impl<T> TableHandle<T> {
    /// Allocate an opaque row identity without deriving it from business data.
    pub fn new_id(&self, ctx: &Invocation) -> Result<String> {
        Owner::check(&self.project, ctx)?;
        Ok(opaque_id())
    }
    pub fn row(&self, ctx: &Invocation, value: T) -> Result<TableRow<T>> {
        Ok(TableRow {
            owner: Owner::check(&self.project, ctx)?,
            table: self.id.clone(),
            value,
        })
    }
    pub fn read<'a>(&self, ctx: &Invocation, row: &'a TableRow<T>) -> Result<&'a T> {
        if row.table != self.id || Owner::check(&self.project, ctx)? != row.owner {
            return Err(denied());
        }
        Ok(&row.value)
    }
}

pub struct WorkspaceHandle {
    scope: std::sync::Arc<()>,
    project: String,
    limits: RuntimeWorkspace,
}
pub struct SandboxHandle {
    workspace: WorkspaceHandle,
    policy: Sandbox,
}
pub struct ReportArtifact {
    id: String,
    owner: Owner,
    output: Workspace,
    grant: Grant,
}
impl ReportArtifact {
    pub fn reference(&self, ctx: &Invocation) -> Result<&str> {
        self.read(ctx)?;
        Ok(&self.id)
    }
    pub fn read(&self, ctx: &Invocation) -> Result<&str> {
        if Owner::check(&self.owner.application, ctx)? != self.owner {
            return Err(denied());
        }
        self.output.open(&self.grant, "report.json")
    }
}

// Deliberately closed renderer. It receives only the contents of the single input mount.
fn render_json(input: &str) -> Result<String> {
    let facts: Value = serde_json::from_str(input).map_err(|_| denied())?;
    serde_json::to_string_pretty(&facts).map_err(|_| denied())
}
impl SandboxHandle {
    /// Never fall back to the offline formatter if the pinned adapter is unavailable.
    pub fn render_isolated(
        &self,
        adapter: &crate::isolation::Sandbox,
        facts: &Value,
        authorized: impl Fn() -> bool,
    ) -> Result<String> {
        let limits = self.workspace.limits;
        let input = serde_json::to_string(facts).map_err(|_| denied())?;
        if input.len() > limits.max_input_bytes || self.policy.network || !authorized() {
            return Err(denied());
        }
        let run = opaque_id();
        let grant = Grant::issue(&run, unix_time_ms() + limits.ttl_ms, &["read", "sandbox"])?;
        let mount = Workspace::mount(
            &run,
            false,
            [("input.json".into(), Artifact::File(input))].into(),
        )?;
        let rendered = adapter.format_json(
            &run,
            &grant,
            mount.open(&grant, "input.json")?,
            limits.max_output_bytes,
            self.policy.timeout_ms,
            &authorized,
        )?;
        let output = Workspace::mount(
            &run,
            false,
            [("report.json".into(), Artifact::File(rendered))].into(),
        )?;
        if !authorized() {
            return Err(denied());
        }
        Ok(output.open(&grant, "report.json")?.into())
    }

    /// In-memory contract fixture. No child process, host paths, environment or network.
    pub fn render(&self, ctx: &Invocation, facts: &Value) -> Result<ReportArtifact> {
        let owner = Owner::check(&self.workspace.project, ctx)?;
        let limits = self.workspace.limits;
        let start = Instant::now();
        let id = opaque_id();
        let grant = Grant::issue(&id, unix_time_ms() + limits.ttl_ms, &["read"])?;
        let input = serde_json::to_string(facts).map_err(|_| denied())?;
        if input.len() > limits.max_input_bytes {
            return Err(denied());
        }
        let mount = Workspace::mount(
            &id,
            false,
            [("input.json".into(), Artifact::File(input))].into(),
        )?;
        let report = render_json(mount.open(&grant, "input.json")?)?;
        if report.len() > limits.max_output_bytes
            || start.elapsed().as_millis() >= u128::from(self.policy.timeout_ms)
        {
            return Err(denied());
        }
        let output = Workspace::mount(
            &id,
            false,
            [("report.json".into(), Artifact::File(report))].into(),
        )?;
        let artifact = ReportArtifact {
            id,
            owner,
            output,
            grant,
        };
        artifact.reference(ctx)?;
        Ok(artifact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;
    const ROOT: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "fixture");
    const FILE: ProjectSource = ProjectSource::new("src/agent360_src/tables/rows.rs", "fixture");
    const WS: RuntimeWorkspace = RuntimeWorkspace {
        id: "reports",
        max_input_bytes: 64,
        max_output_bytes: 32,
        ttl_ms: 60000,
    };
    const POLICY: Sandbox = Sandbox {
        id: "renderer",
        workspace: "reports",
        renderer: "json-pretty-v1",
        network: false,
        timeout_ms: 1000,
    };

    #[derive(JsonSchema)]
    struct Row {
        value: u32,
    }
    fn base() -> ProjectBuilder {
        Project::builder("demo", ROOT)
    }
    #[test]
    fn reject_unbound_or_unsafe_offline_resources() {
        for policy in [
            Sandbox {
                network: true,
                ..POLICY
            },
            Sandbox {
                renderer: "shell",
                ..POLICY
            },
            Sandbox {
                timeout_ms: 0,
                ..POLICY
            },
            Sandbox {
                workspace: "missing",
                ..POLICY
            },
        ] {
            assert!(
                base()
                    .workspace(WS, FILE)
                    .sandbox(policy, FILE)
                    .build()
                    .is_err()
            );
        }
        assert!(
            base()
                .workspace(
                    RuntimeWorkspace {
                        max_output_bytes: 0,
                        ..WS
                    },
                    FILE
                )
                .build()
                .is_err()
        );
        assert!(
            base()
                .table(
                    ProjectTable::<Row>::new("rows").belongs_to::<String>("parents"),
                    FILE
                )
                .table(ProjectTable::<Row>::new("parents"), FILE)
                .build()
                .is_err()
        );
        assert!(
            base()
                .resource(ProjectResource::new(
                    "workspace",
                    "reports",
                    FILE,
                    json!({})
                ))
                .sandbox(POLICY, FILE)
                .build()
                .is_err()
        );
    }

    #[test]
    fn rows_and_artifacts_are_owner_scoped_bounded_and_revocable() -> Result<()> {
        let builder = base()
            .sandbox(POLICY, FILE)
            .workspace(WS, FILE)
            .workspace(RuntimeWorkspace { id: "other", ..WS }, FILE)
            .table(ProjectTable::<Row>::new("rows"), FILE);
        let mut bindings = ProjectBindings::new("demo", &builder.declarations);
        bindings.validate()?;
        let other = bindings.workspace("other")?;
        assert!(bindings.sandbox("renderer", &other).is_err());
        let foreign = ProjectBindings::new("demo", &builder.declarations).workspace("reports")?;
        assert!(bindings.sandbox("renderer", &foreign).is_err());
        let workspace = bindings.workspace("reports")?;
        let sandbox = bindings.sandbox("renderer", &workspace)?;
        let table = bindings.table::<Row>("rows")?;
        let ctx = Invocation {
            application: "demo".into(),
            caller: "owner".into(),
            user_id: Some("user".into()),
            ..Default::default()
        };
        let row = table.row(&ctx, Row { value: 42 })?;
        assert_eq!(table.read(&ctx, &row)?.value, 42);
        let report = sandbox.render(&ctx, &json!({"value":42}))?;
        assert_eq!(report.read(&ctx)?, "{\n  \"value\": 42\n}");
        for denied in [
            Invocation {
                caller: "different".into(),
                ..ctx.clone()
            },
            Invocation {
                user_id: None,
                ..ctx.clone()
            },
            Invocation {
                application: "other".into(),
                ..ctx.clone()
            },
        ] {
            assert!(table.read(&denied, &row).is_err());
            assert!(report.reference(&denied).is_err());
        }
        assert!(sandbox.render(&ctx, &json!("a".repeat(80))).is_err());
        assert!(sandbox.render(&ctx, &json!("a".repeat(36))).is_err());
        let mut expired = sandbox.render(&ctx, &json!({"value":42}))?;
        expired.grant = Grant::issue(&expired.id, unix_time_ms() + 20, &["read"])?;
        std::thread::sleep(std::time::Duration::from_millis(25));
        assert!(expired.read(&ctx).is_err());
        let fresh = sandbox.render(&ctx, &json!({"value":42}))?;
        assert_ne!(fresh.reference(&ctx)?, expired.id);
        assert!(expired.read(&ctx).is_err());
        report.grant.revoke();
        assert!(report.read(&ctx).is_err());
        Ok(())
    }
}
