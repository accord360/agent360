//! One command boundary for source inspection, workspace verification and execution.
use crate::{
    ApplicationDefinition, Error, IdentityPolicy, Project, Result, VerifiedCaller,
    settings::{ProcessEnvironment, SecretString, SettingOverrides},
    workspace::{Inventory, Selection, projects_command},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

mod inputs;
pub use inputs::Inputs;

#[derive(Clone, Copy)]
pub struct BuildInputs {
    root: &'static Path,
    digests: &'static str,
    evidence: &'static str,
}

impl BuildInputs {
    #[doc(hidden)]
    pub fn embedded(root: &'static str, digests: &'static str, evidence: &'static str) -> Self {
        Self {
            root: Path::new(root),
            digests,
            evidence,
        }
    }
    pub fn hashes(&self) -> Result<BTreeMap<String, String>> {
        serde_json::from_str(self.digests)
            .map_err(|_| Error("invalid compiled source evidence".into()))
    }
    pub fn evidence(&self) -> crate::git::Evidence {
        crate::git::Evidence::parse(self.evidence)
    }
    fn check_checkout(&self, selected: Option<&Selection>) -> Result<()> {
        let Some(target) = selected else {
            return Ok(());
        };
        let denied = || Error("selected checkout does not match the build root".into());
        let workspace =
            PathBuf::from(std::env::var_os("AGENT360_WORKSPACE_ROOT").ok_or_else(denied)?);
        let root = workspace
            .join(&target.binding.root)
            .canonicalize()
            .map_err(|_| denied())?;
        if root != self.root.canonicalize().map_err(|_| denied())? {
            return Err(denied());
        }
        Ok(())
    }
    /// A custom deployment can supply a credential-free inspection constructor
    /// separately. Only one constructor runs for a given command.
    pub fn dispatch(
        self,
        id: &str,
        inspect: impl FnOnce() -> Result<Project>,
        run: impl FnOnce(Vec<String>, Option<&Selection>) -> Result<()>,
    ) -> Result<()> {
        self.command(
            std::env::args().skip(1).collect(),
            Some(id),
            inspect,
            |args, target, _| run(args, target),
        )
    }
    fn command(
        self,
        mut args: Vec<String>,
        id: Option<&str>,
        construct: impl FnOnce() -> Result<Project>,
        run: impl FnOnce(Vec<String>, Option<&Selection>, Option<Project>) -> Result<()>,
    ) -> Result<()> {
        if args.first().is_some_and(|s| s == "projects") {
            return projects_command(&args[1..]);
        }
        let project = if args.first().is_some_and(|a| a == "--project") {
            if args.len() < 2 {
                return Err(Error("missing project ID".into()));
            }
            args.drain(..2).nth(1)
        } else {
            None
        };
        if args.iter().any(|s| s == "--project") {
            return Err(Error(
                "--project must appear once before the command".into(),
            ));
        }
        let inventory = Inventory::configured()?;
        let selected = match &inventory {
            Some(i) => Some(i.select(project.as_deref())?),
            None if project.is_some() => return Err(Error("workspace is not configured".into())),
            None => None,
        };
        let hashes = self.hashes()?;
        if let (Some(target), Some(id)) = (selected, id) {
            target.verify(id, &hashes)?;
        }
        let mode = args.first().map(String::as_str);
        let inspect = matches!(
            mode,
            Some("generate" | "generate-sources" | "check" | "check-sources" | "inspect-sources")
        );
        if inspect {
            if args.len() != 1 {
                return Err(Error("unexpected source command arguments".into()));
            }
            if mode != Some("inspect-sources") {
                self.check_checkout(selected)?;
            }
        }
        if !inspect && id.is_some() {
            return run(args, selected, None);
        }
        let project = construct()?;
        if id.is_some_and(|id| id != project.id()) {
            return Err(Error("wrong compiled project".into()));
        }
        if let Some(target) = selected {
            target.verify(project.id(), &hashes)?;
        }
        if matches!(mode, Some("generate" | "generate-sources")) {
            return project.generate_sources(self.root);
        }
        let sources = project.compiled_sources(&hashes)?;
        if inspect {
            if mode != Some("inspect-sources") {
                project.check_sources(self.root)?;
            }
            if mode != Some("check-sources") {
                println!("{}", serde_json::json!(project.inspect_sources(&sources)?));
            }
            return Ok(());
        }
        run(args, selected, Some(project))
    }
}

/// Deferred construction keeps command discovery independent of providers.
pub struct CompiledProject {
    build: BuildInputs,
    constructor: fn() -> Result<Project>,
}
impl CompiledProject {
    #[doc(hidden)]
    pub fn new(build: BuildInputs, constructor: fn() -> Result<Project>) -> Self {
        Self { build, constructor }
    }
    pub fn verified(self) -> Result<Project> {
        let project = (self.constructor)()?;
        project.compiled_sources(&self.build.hashes()?)?;
        Ok(project)
    }
    pub fn run(self) -> Result<()> {
        let hashes = self.build.hashes()?;
        self.build.command(
            std::env::args().skip(1).collect(),
            None,
            self.constructor,
            move |args, selected, instance| {
                let project =
                    instance.ok_or_else(|| Error("missing project constructor".into()))?;
                let mut app = defaults(project, hashes)?;
                if let Some(target) = selected {
                    app = app.with_workspace(crate::Workspace {
                        project: target.binding.id.clone(),
                        ..Default::default()
                    });
                }
                app.run_with(args, &ProcessEnvironment, SettingOverrides::default())
            },
        )
    }
}

impl crate::ProjectBuilder {
    /// Select the storage plan from this inventory once. Deployment settings
    /// resolve before any workflow factory or optional activation runs.
    pub fn deployment(
        self,
        tables: bool,
        configure: impl FnOnce(
            Self,
            &crate::settings::ResolvedSettings,
            &mut crate::LaunchConfig,
            &crate::StorageServices,
            &crate::Workspace,
        ) -> Result<()>
        + 'static,
    ) -> Result<ApplicationDefinition> {
        let plan = self.startup_storage(tables)?;
        let signals = self.signals;
        let id = self.application_key().to_owned();
        let callers = self.identity.as_ref().and_then(|i| i.callers);
        let pending = std::cell::RefCell::new(Some((self, configure)));
        let app = ApplicationDefinition::with_resources(
            id,
            move |settings, config, services, workspace| {
                let (inventory, prepare) = pending
                    .take()
                    .ok_or_else(|| Error("project already constructed".into()))?;
                prepare(inventory, settings, config, services, workspace)
            },
        )
        .with_storage_plan(plan)
        .with_observability(signals);
        Ok(match callers {
            Some(resolve) => app.with_identity(resolve()?),
            None => app,
        })
    }
}

/// Public HTTP embedding path. The transport receives the same checked router
/// regardless of who owns the listener. No provider or Slack activation is inferred.
pub struct Launcher {
    project: CompiledProject,
    server: crate::ServerSettings,
    stores: BTreeMap<String, crate::StorageServices>,
    project_id: Option<String>,
}
impl Launcher {
    pub fn new(project: CompiledProject) -> Self {
        Self {
            project,
            server: crate::ServerSettings::local(),
            stores: BTreeMap::new(),
            project_id: None,
        }
    }
    pub fn server(mut self, server: crate::ServerSettings) -> Self {
        self.server = server;
        self
    }
    pub fn project(mut self, id: &str) -> Self {
        self.project_id = Some(id.to_owned());
        self
    }
    pub fn storage(mut self, name: &str, services: crate::StorageServices) -> Result<Self> {
        if self.stores.insert(name.to_owned(), services).is_some() {
            return Err(Error("duplicate storage binding".into()));
        }
        Ok(self)
    }
    pub async fn serve(self) -> Result<()> {
        self.serve_with(crate::server::DefaultHost).await
    }
    pub async fn serve_with(self, host: impl crate::server::HostAdapter) -> Result<()> {
        self.server.validate(host.capabilities())?;
        let (app, server, _signals) = self.prepare()?;
        server.serve_with(std::sync::Arc::new(app), host).await
    }
    fn prepare(
        self,
    ) -> Result<(
        crate::LaunchApp,
        crate::ServerSettings,
        Option<crate::observability::TelemetryGuard>,
    )> {
        use crate::{Application, ApplicationConfig, StorageServices, StoreBinding, Workspace};
        let selected = Inventory::configured()?;
        let mut workspace = Workspace::default();
        let hashes = self.project.build.hashes()?;
        let project = (self.project.constructor)()?;
        let sources = project.compiled_sources(&hashes)?;
        if let Some(inventory) = selected {
            let target = inventory.select(self.project_id.as_deref())?;
            target.verify(project.id(), &hashes)?;
            workspace.project = target.binding.id.clone();
            if self.stores.is_empty() {
                return Err(Error("a workspace requires supplied storage".into()));
            }
        } else if self.project_id.is_some() {
            return Err(Error("workspace is not configured".into()));
        }
        let signals = project.observability().map(|c| c.start(true)).transpose()?;
        let services = if let Some(plan) = project.storage_plan() {
            let mut bindings = self
                .stores
                .iter()
                .map(|(key, service)| (key.as_str(), StoreBinding::Supplied(service)))
                .collect::<BTreeMap<_, _>>();
            if bindings.is_empty() {
                bindings.insert(plan.id, StoreBinding::Fixture);
            }
            plan.activate(bindings, false)?
        } else if self.stores.is_empty() {
            let store = match project.storage_component() {
                Some(storage) => storage.build_offline()?,
                None => crate::MemoryRunStore::default(),
            };
            let mut offline = StorageServices::shared(std::sync::Arc::new(store), false);
            if let Some(caps) = project.storage_requirements() {
                if !caps.memory {
                    offline.memory_store = None;
                }
                if !caps.conversations {
                    offline.conversation_store = None;
                }
            }
            offline
        } else {
            return Err(Error(
                "supplied roles require a selected storage plan".into(),
            ));
        };
        let services = services.in_workspace(&workspace, project.id())?;
        let mut staging = ApplicationConfig::new(services.run_store);
        staging.conversation_store = services.conversation_store;
        staging.memory_store = services.memory_store;
        let mut config = project.bind_launch_storage(&staging)?;
        config.runtime.project_sources = Some(sources);
        config.runtime.linked_sources = true;
        config.runtime.storage_durable = Some(services.durable);
        let app = Application::from_config_in(config, workspace)?;
        app.release_ready()?;
        Ok((app, self.server, signals))
    }
}

/// Optional deployment-specific settings for projects with their own identity
/// policy or fixtures. The command lifecycle and project selection stay in the SDK.
#[cfg(unix)]
pub struct Deployment {
    pub key: &'static str,
    pub inspect: fn() -> Result<Project>,
    pub configure: fn() -> Result<ApplicationDefinition>,
    pub studio: crate::bootstrap::DeveloperStudio<'static>,
}
#[cfg(unix)]
impl Deployment {
    pub fn run(self, inputs: BuildInputs) -> Result<()> {
        ProjectSettings::new(self.key, self.inspect, self.configure)
            .studio(self.studio)
            .run(inputs, std::env::args().skip(1).collect())
    }
}

/// Both a minimal project and a configured project use the same launch macro.
#[doc(hidden)]
pub trait Entry: Sized {
    fn start(inputs: BuildInputs, entry: fn() -> Self) -> Result<()>;
}
#[doc(hidden)]
pub fn start<T: Entry>(inputs: BuildInputs, entry: fn() -> T) -> Result<()> {
    T::start(inputs, entry)
}
impl Entry for Result<Project> {
    fn start(inputs: BuildInputs, entry: fn() -> Self) -> Result<()> {
        CompiledProject::new(inputs, entry).run()
    }
}

/// Project-owned choices. The SDK selects inspection or execution before
/// resolving any credentials or constructing the application.
pub struct ProjectSettings {
    key: &'static str,
    inspect: fn() -> Result<Project>,
    configure: Box<dyn FnOnce(BuildInputs) -> Result<ApplicationDefinition>>,
    #[cfg(unix)]
    studio: Option<crate::bootstrap::DeveloperStudio<'static>>,
}
impl ProjectSettings {
    pub fn new(
        key: &'static str,
        inspect: fn() -> Result<Project>,
        configure: fn() -> Result<ApplicationDefinition>,
    ) -> Self {
        Self {
            key,
            inspect,
            configure: Box::new(move |_| configure()),
            #[cfg(unix)]
            studio: None,
        }
    }
    /// Customize a portable project without taking over bootstrap or defaults.
    pub fn from_project(key: &'static str, build: fn() -> Result<Project>) -> Self {
        Self {
            key,
            inspect: build,
            configure: Box::new(move |inputs| {
                let project = build()?;
                if project.id() != key {
                    return Err(Error("wrong compiled project".into()));
                }
                defaults(project, inputs.hashes()?)
            }),
            #[cfg(unix)]
            studio: None,
        }
    }
    pub fn customize(
        mut self,
        apply: impl FnOnce(ApplicationDefinition) -> Result<ApplicationDefinition> + 'static,
    ) -> Self {
        let configure = self.configure;
        self.configure = Box::new(move |inputs| apply(configure(inputs)?));
        self
    }
    pub fn server(self, server: crate::ServerSettings) -> Self {
        self.customize(move |app| Ok(app.with_server(server)))
    }
    /// Resolve caller policy only on execution, after source inspection.
    pub fn identity_with(self, policy: fn() -> Result<IdentityPolicy>) -> Self {
        self.customize(move |app| Ok(app.with_identity(policy()?)))
    }
    /// Resolve the same application settings for embedded hosts as for launch.
    pub fn application_definition(self, inputs: BuildInputs) -> Result<ApplicationDefinition> {
        (self.configure)(inputs)
    }
    pub fn identity(self, policy: IdentityPolicy) -> Self {
        self.customize(move |app| Ok(app.with_identity(policy)))
    }
    #[cfg(unix)]
    pub fn studio(mut self, studio: crate::bootstrap::DeveloperStudio<'static>) -> Self {
        self.studio = Some(studio);
        self
    }
    pub fn run(self, inputs: BuildInputs, args: Vec<String>) -> Result<()> {
        inputs.command(
            args,
            Some(self.key),
            self.inspect,
            move |args, selected, _| {
                let mut app = (self.configure)(inputs)?;
                if let Some(target) = selected {
                    app = app.with_workspace(crate::Workspace {
                        project: target.binding.id.clone(),
                        ..Default::default()
                    });
                }
                #[cfg(unix)]
                if let Some(studio) = self.studio {
                    return app.run_with_studio(args, &ProcessEnvironment, studio);
                }
                app.run_with(args, &ProcessEnvironment, SettingOverrides::default())
            },
        )
    }
}
impl Entry for ProjectSettings {
    fn start(inputs: BuildInputs, entry: fn() -> Self) -> Result<()> {
        entry().run(inputs, std::env::args().skip(1).collect())
    }
}

impl BuildInputs {
    /// Stage verified sources and storage together. Publish only after all
    /// release migrations and optional resource bindings have succeeded.
    pub fn install(
        &self,
        builder: crate::ProjectBuilder,
        config: &mut crate::LaunchConfig,
        table_workflow: Option<&str>,
        release: String,
        customize: impl FnOnce(&mut crate::LaunchConfig) -> Result<()>,
    ) -> Result<()> {
        let project = builder.build_verified(&self.hashes()?)?;
        let sources = project.source_index()?;
        let mut staged = project.bind_launch_storage(config)?;
        if let Some(id) = table_workflow {
            staged.runtime.ready_tables.extend(
                sources
                    .references
                    .get(&format!("workflow/{id}"))
                    .into_iter()
                    .flatten()
                    .filter(|id| id.starts_with("table/"))
                    .cloned(),
            );
        }
        staged.runtime.project_sources = Some(sources);
        staged.runtime.release = release;
        customize(&mut staged)?;
        *config = staged;
        Ok(())
    }
}

fn defaults(project: Project, hashes: BTreeMap<String, String>) -> Result<ApplicationDefinition> {
    let key = project.id().to_owned();
    let plan = project.storage_plan();
    let signals = project.observability();
    let caps = project.storage_requirements();
    let identity = if let Some(resolve) = project.identity.as_ref().and_then(|i| i.callers) {
        resolve()?
    } else {
        let local = VerifiedCaller::new("local-developer")?;
        IdentityPolicy::new()
            .with_local_caller(local.clone())
            .with_demo_bearer(local, SecretString::new("agent360-local-demo"))
    };
    let mut app = ApplicationDefinition::new(key, move |_, host| {
        let mut config = project.bind_launch_storage(host)?;
        config.runtime.project_sources = Some(project.compiled_sources(&hashes)?);
        *host = config;
        Ok(())
    })
    .with_identity(identity)
    .with_observability(signals);
    if let Some(plan) = plan {
        app = app.with_storage_plan(plan);
    }
    if let Some(caps) = caps {
        app = app.with_storage_capabilities(caps);
    }
    Ok(app)
}
