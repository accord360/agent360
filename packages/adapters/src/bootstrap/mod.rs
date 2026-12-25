//! Application startup with concrete storage and CLI/HTTP/Slack adapters.
use crate::incoming::cli::CliConfig;
mod command;
mod constants;
mod identity;
mod slack;
mod storage;

pub use identity::IdentityPolicy;
pub use slack::{SlackAgent, SlackFixture};
pub use storage::{LaunchStore, StorageCapabilities, StorageServices};

use crate::incoming::api::{
    http::ApiConfig,
    slack_connection::{SlackConnectionMode, SlackConnections},
};
use agent360_application::{
    AgentRegistration, Application, ApplicationConfig, ChatSurface, Graph, ModelProvider,
    RunnableApplication, Tool, Trigger, TriggeredWorkflow, VerifiedCaller,
    settings::{
        Configured, EnvField, Environment, ProcessEnvironment, Profile, Requirement, Resolution,
        ResolvedSettings, SecretString, SettingOverrides, SettingsCatalog, manage_template,
    },
};
use agent360_core::{Error, Result};
use command::{ApiCommand, Command};
use constants::{API, API_DEMO_BEARER, API_EXTERNAL, HTTP, SELECT_STORAGE, STORAGE};
use identity::{ApiIdentity, BearerIdentity};
use slack::{ApiSlack, SlackSettings};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::Arc,
};
use storage::StorageFields;

pub type LaunchApp = Application<'static, LaunchStore>;
pub type LaunchConfig = ApplicationConfig<'static, LaunchStore>;

type Configuration = Box<dyn Fn(&ResolvedSettings, &mut LaunchConfig) -> Result<()>>;
type Demo = Box<dyn Fn(LaunchApp, &VerifiedCaller, &[String]) -> Result<()>>;
type SelectProfile = Box<dyn Fn(&ResolvedSettings, &mut Profile)>;

/// Settings-backed definitions join the regular ApplicationConfig collections.
pub enum Component {
    Agent(AgentRegistration<'static>),
    Workflow(String, Graph),
    Trigger(String, Trigger),
    TriggeredWorkflow(TriggeredWorkflow),
    Tool(String, Arc<dyn Tool>),
    Provider(String, Arc<dyn ModelProvider>),
    Surface(String, ChatSurface),
    ConversationStore(Arc<dyn agent360_core::StateStore>),
    MemoryStore(Arc<dyn agent360_core::StateStore>),
}

impl Component {
    fn append(self, config: &mut LaunchConfig) {
        match self {
            Self::Agent(value) => config.agents.push(value),
            Self::Workflow(key, value) => config.workflows.push((key, value)),
            Self::Trigger(key, value) => config.triggers.push((key, value)),
            Self::TriggeredWorkflow(value) => config.triggered_workflows.push(value),
            Self::Tool(key, value) => config.tools.push((key, value)),
            Self::Provider(key, value) => config.providers.push((key, value)),
            Self::Surface(key, value) => config.surfaces.push((key, value)),
            Self::ConversationStore(value) => config.conversation_store = Some(value),
            Self::MemoryStore(value) => config.memory_store = Some(value),
        }
    }
}

#[cfg(unix)]
pub mod developer;

pub struct ApplicationDefinition {
    #[cfg(unix)]
    studio_socket: Option<std::path::PathBuf>,
    key: String,
    configure: Configuration,
    catalog: SettingsCatalog,
    components: Vec<Configured<Component>>,
    profile_selector: Option<SelectProfile>,
    flags: BTreeMap<String, EnvField<bool>>,
    demo: Option<Demo>,
    slack: Vec<SlackAgent>,
    fixture: Option<SlackFixture>,
    identity: IdentityPolicy,
    environment_prefix: String,
    storage_capabilities: StorageCapabilities,
    offline_storage: fn() -> Result<agent360_storage::MemoryRunStore>,
    listen: SocketAddr,
    supplied_storage: Option<StorageServices>,
}

impl ApplicationDefinition {
    pub fn new(
        key: impl Into<String>,
        configure: impl Fn(&ResolvedSettings, &mut LaunchConfig) -> Result<()> + 'static,
    ) -> Self {
        Self {
            #[cfg(unix)]
            studio_socket: None,
            key: key.into(),
            configure: Box::new(configure),
            catalog: SettingsCatalog::default(),
            components: vec![],
            profile_selector: None,
            flags: BTreeMap::new(),
            demo: None,
            slack: vec![],
            fixture: None,
            identity: IdentityPolicy::new(),
            environment_prefix: "AGENT360_".into(),
            storage_capabilities: StorageCapabilities::default(),
            offline_storage: || Ok(Default::default()),
            listen: DEFAULT_LISTEN,
            supplied_storage: None,
        }
    }

    /// Restrict demo Studio access to a socket in a private, application-owned directory.
    #[cfg(unix)]
    pub fn with_studio_socket(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.studio_socket = Some(path.into());
        self
    }

    pub fn with_identity(mut self, policy: IdentityPolicy) -> Self {
        self.identity = policy;
        self
    }

    pub fn with_environment_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.environment_prefix = prefix.into();
        self
    }

    pub fn with_offline_storage(
        mut self,
        factory: fn() -> Result<agent360_storage::MemoryRunStore>,
    ) -> Self {
        self.offline_storage = factory;
        self
    }

    pub fn with_storage_capabilities(mut self, capabilities: StorageCapabilities) -> Self {
        self.storage_capabilities = capabilities;
        self
    }

    pub fn with_listen_address(mut self, listen: SocketAddr) -> Self {
        self.listen = listen;
        self
    }

    pub fn with_storage(mut self, services: StorageServices) -> Self {
        self.supplied_storage = Some(services);
        self
    }

    /// Start with explicit arguments and a read-only environment source.
    pub fn run_with(
        self,
        arguments: Vec<String>,
        environment: &dyn Environment,
        overrides: SettingOverrides,
    ) -> Result<()> {
        Launcher::new(self)?.run_with(arguments, environment, overrides)
    }

    pub fn settings(&mut self) -> &mut SettingsCatalog {
        &mut self.catalog
    }

    /// Enable application-specific settings based on resolved selector values.
    pub fn select_profile(&mut self, select: impl Fn(&ResolvedSettings, &mut Profile) + 'static) {
        self.profile_selector = Some(Box::new(select));
    }

    pub fn with_component(&mut self, component: Configured<Component>) -> Result<()> {
        let mut declarations = self.catalog.clone();
        component.declare(&mut declarations)?;
        self.catalog = declarations;
        self.components.push(component);
        Ok(())
    }

    /// Declare one application-owned boolean setting that can be enabled by an API flag.
    pub fn api_flag(&mut self, owner: &str, flag: &str, field: EnvField<bool>) -> Result<()> {
        if !flag.strip_prefix("--").is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        }) || matches!(flag, "--slack-mode" | "--slack-manifest-mode" | "--storage")
            || self.flags.contains_key(flag)
        {
            return Err(Error(
                "invalid, duplicate or reserved application API flag".into(),
            ));
        }
        self.catalog
            .declare(owner, &field, api_requirement("Optional for the API."))?;
        self.flags.insert(flag.into(), field);
        Ok(())
    }

    pub fn with_demo(
        mut self,
        demo: impl Fn(LaunchApp, &VerifiedCaller) -> Result<()> + 'static,
    ) -> Self {
        self.demo = Some(Box::new(move |app, caller, _| demo(app, caller)));
        self
    }

    /// Configure an offline demo that accepts arguments after `demo`.
    pub fn with_demo_arguments(
        mut self,
        demo: impl Fn(LaunchApp, &VerifiedCaller, &[String]) -> Result<()> + 'static,
    ) -> Self {
        self.demo = Some(Box::new(demo));
        self
    }

    pub fn with_slack(mut self, connections: Vec<SlackAgent>) -> Self {
        self.slack = connections;
        self
    }

    pub fn with_slack_fixture(mut self, fixture: SlackFixture) -> Self {
        self.fixture = Some(fixture);
        self
    }
}

impl RunnableApplication for ApplicationDefinition {
    fn launch(self) -> Result<()> {
        Launcher::new(self)?.run()
    }
}

struct Launcher {
    definition: ApplicationDefinition,
    storage: StorageFields,
    token: EnvField<SecretString>,
    studio: EnvField<SecretString>,
    manifest: EnvField<SlackConnectionMode>,
    slack: SlackSettings,
}

const DEFAULT_LISTEN: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 3600);

impl Launcher {
    pub fn new(mut definition: ApplicationDefinition) -> Result<Self> {
        if definition.key.trim().is_empty() {
            return Err(Error("application needs a stable nonblank key".into()));
        }
        let slack = SlackSettings::new(&definition.key, std::mem::take(&mut definition.slack))?;
        let environment_prefix = &definition.environment_prefix;
        let storage = StorageFields::new(environment_prefix);
        storage.declare(&mut definition.catalog)?;
        slack.declare(&mut definition.catalog)?;
        let manifest = EnvField::new(
            format!("{environment_prefix}SLACK_MANIFEST_MODE"),
            "Preview a Slack manifest. Use http or socket.",
            command::manifest_mode,
        );
        definition.catalog.selector(
            HTTP,
            &manifest,
            api_requirement("Optional for API startup."),
        )?;
        let token = EnvField::secret(
            format!("{environment_prefix}TOKEN"),
            "Bearer token for the built-in demo identity policy.",
            |value| !value.trim().is_empty() && !value.chars().any(char::is_whitespace),
        );
        definition.catalog.declare(
            HTTP,
            &token,
            Requirement::When {
                active: vec![API_DEMO_BEARER.into()],
                required: vec![API_EXTERNAL.into()],
                condition: "Required for a non-loopback API using the demo bearer policy.".into(),
            },
        )?;
        let studio = EnvField::secret(
            format!("{environment_prefix}STUDIO_TOKEN"),
            "Separate Studio bearer token for loopback development only.",
            |v| v.len() >= 24 && !v.chars().any(char::is_whitespace),
        );
        definition.catalog.declare(
            HTTP,
            &studio,
            api_requirement("Optional loopback Studio access."),
        )?;
        Ok(Self {
            definition,
            storage,
            studio,
            token,
            manifest,
            slack,
        })
    }

    pub fn run(self) -> Result<()> {
        self.run_with(
            std::env::args().skip(1).collect(),
            &ProcessEnvironment,
            SettingOverrides::default(),
        )
    }

    pub fn run_with(
        self,
        args: Vec<String>,
        environment: &dyn Environment,
        overrides: SettingOverrides,
    ) -> Result<()> {
        let flags = self
            .definition
            .flags
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>();
        match Command::parse(args, self.definition.listen, &flags)? {
            Command::Help => {
                self.print_help();
                Ok(())
            }
            Command::Template(destination) => {
                let generated = self.definition.catalog.render_template();
                if let Some((path, check)) = destination {
                    manage_template(&path, &generated, check)
                } else {
                    print!("{generated}");
                    Ok(())
                }
            }
            Command::Discover(api, storage) => self.discover(&api, storage),
            command => self.launch(command, environment, overrides),
        }
    }

    fn print_help(&self) {
        println!(
            "{} [start-api [LISTEN] [--slack-mode fixture|http|socket|off] [--slack-manifest-mode http|socket] | start-cli <command> | link-slack-user [agent] <verified Slack member ID>]",
            self.definition.key
        );
        if !self.definition.flags.is_empty() {
            println!(
                "Application API flags: {}",
                self.definition
                    .flags
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        println!(
            "discover-env [LISTEN] [--storage memory|sqlite|postgres] [API options]\nenv-example [--write PATH | --check PATH]\ndemo [arguments] runs the offline demo; without a mode, run it with defaults."
        );
    }

    fn api_profile(&self, command: &ApiCommand, profile: &mut Profile) {
        profile.enable(API);
        if matches!(
            self.definition.identity.api,
            Some(ApiIdentity::DemoBearer { .. })
        ) {
            profile.enable(API_DEMO_BEARER);
            if !command.listen.ip().is_loopback() {
                profile.enable(API_EXTERNAL);
            }
        }
    }

    fn discover(&self, api: &ApiCommand, storage: Option<&str>) -> Result<()> {
        let mut profile = Profile::default();
        self.api_profile(api, &mut profile);
        if self.definition.supplied_storage.is_none() {
            profile.enable(SELECT_STORAGE);
            if let Some(storage) = storage {
                profile.enable(storage);
            }
        }
        let mut resolution = Resolution::default();
        self.slack.select(
            api,
            api.manifest,
            self.definition.fixture.as_ref(),
            &mut profile,
            &mut resolution,
        );
        resolution.finish()?;
        print!("{}", self.definition.catalog.discover(&profile));
        Ok(())
    }

    fn launch(
        &self,
        command: Command,
        environment: &dyn Environment,
        mut overrides: SettingOverrides,
    ) -> Result<()> {
        let mut startup =
            agent360_core::telemetry::Operation::start(agent360_core::telemetry::STARTUP);
        let mut resolution = Resolution::default();
        let mut profile = Profile::default();
        if let Command::Api(api) = &command {
            self.api_profile(api, &mut profile);
            if let Some(mode) = api.manifest {
                overrides.set(&self.manifest, mode);
            }
            for flag in &api.flags {
                overrides.set(&self.definition.flags[flag], true);
            }
        }
        if self.definition.supplied_storage.is_none() {
            profile.enable(SELECT_STORAGE);
        }
        self.definition.catalog.resolve_selectors(
            &profile,
            environment,
            &overrides,
            &mut resolution,
        );
        if let Some(select) = &self.definition.profile_selector {
            select(resolution.settings(), &mut profile);
        }
        let durable = match &self.definition.supplied_storage {
            Some(services) => Some(services.durable),
            None => self.storage.select(&mut profile, &mut resolution),
        };
        let mut selected_slack = None;
        let mut link = None;
        match &command {
            Command::Api(api) => {
                if self.definition.identity.api.is_none() {
                    resolution.problem(
                        HTTP,
                        "identity",
                        "an explicit trusted API verifier is required",
                    );
                }
                if !resolution.failed(self.manifest.name()) {
                    let manifest = resolution.settings().get(&self.manifest).copied();
                    let selected = self.slack.select(
                        api,
                        manifest,
                        self.definition.fixture.as_ref(),
                        &mut profile,
                        &mut resolution,
                    );
                    if selected.live() && durable == Some(false) {
                        resolution.problem(
                            STORAGE,
                            "Slack",
                            "live Slack modes require durable storage",
                        );
                    }
                    selected_slack = Some(selected);
                }
            }
            Command::Link { agent, member } => {
                let policy = self.definition.identity.link.as_deref().ok_or_else(|| {
                    Error("Slack member linking requires an explicit trusted policy".into())
                })?;
                let index = self.slack.link_profile(agent.as_deref(), &mut profile)?;
                let caller = self.slack.authorize_link(index, member, policy)?;
                if durable == Some(false) {
                    resolution.problem(STORAGE, "Slack", "configure durable SQLite or PostgreSQL before linking a verified Slack user");
                }
                link = Some((index, caller));
            }
            Command::Cli(_) | Command::Demo(_) if self.definition.identity.local.is_none() => {
                resolution.problem(
                    HTTP,
                    "identity",
                    "an explicit trusted local caller is required",
                );
            }
            _ => {}
        }
        self.definition
            .catalog
            .resolve_fields(&profile, environment, &overrides, &mut resolution);
        let settings =
            agent360_core::telemetry::observe(agent360_core::telemetry::CONFIGURATION, || {
                resolution.finish()
            })?;
        let connections = selected_slack
            .as_ref()
            .map(|selected| self.slack.connections(selected, &settings))
            .transpose()?;
        let services = match &self.definition.supplied_storage {
            Some(services) => services.clone(),
            None => self.storage.open(
                &settings,
                self.definition.storage_capabilities,
                self.definition.offline_storage,
            )?,
        };
        let app = self.build(&services, &settings)?;
        startup.success();
        drop(startup);
        match command {
            Command::Api(api) => {
                let config = self.configure_api(
                    &app,
                    &services,
                    &settings,
                    api,
                    selected_slack.expect("API preflight"),
                    connections.expect("API connections"),
                )?;
                println!("Starting Agent360 API on {}", config.listen);
                tokio::runtime::Runtime::new()
                    .map_err(|_| Error("cannot initialize API runtime".into()))?
                    .block_on(app.start_api(config))
            }
            Command::Cli(arguments) => {
                app.start_cli(CliConfig::new(arguments, self.local_caller()?.clone()))
            }
            Command::Demo(arguments) => self
                .definition
                .demo
                .as_ref()
                .ok_or_else(|| Error("no default command configured; use help".into()))?(
                app,
                self.local_caller()?,
                &arguments,
            ),
            Command::Link { member, .. } => {
                let (index, caller) = link.expect("link was authorized during preflight");
                self.slack
                    .link(index, &member, &caller, &app, &services, &settings)
            }
            _ => unreachable!("discovery commands do not launch an application"),
        }
    }

    fn local_caller(&self) -> Result<&VerifiedCaller> {
        self.definition
            .identity
            .local
            .as_ref()
            .ok_or_else(|| Error("trusted local caller unavailable".into()))
    }

    fn build(&self, services: &StorageServices, settings: &ResolvedSettings) -> Result<LaunchApp> {
        let mut config = ApplicationConfig::new(services.run_store.clone());
        config.runtime.application = self.definition.key.clone();
        config.conversation_store = services.conversation_store.clone();
        config.memory_store = services.memory_store.clone();
        (self.definition.configure)(settings, &mut config)?;
        for component in &self.definition.components {
            component.build(settings)?.append(&mut config);
        }
        if config.runtime.application != self.definition.key {
            return Err(Error(
                "runtime application key must match the launch definition".into(),
            ));
        }
        Application::from_config(config)
    }

    fn configure_api(
        &self,
        app: &LaunchApp,
        services: &StorageServices,
        settings: &ResolvedSettings,
        command: ApiCommand,
        selected: ApiSlack,
        connections: SlackConnections,
    ) -> Result<ApiConfig> {
        #[cfg(unix)]
        let mut private_studio = None;
        let identity = match self
            .definition
            .identity
            .api
            .as_ref()
            .expect("API identity was validated")
        {
            ApiIdentity::Trusted(verifier) => verifier.clone(),
            ApiIdentity::DemoBearer {
                caller,
                loopback_token,
            } => {
                let token = settings.get(&self.token).unwrap_or(loopback_token).clone();
                let studio = settings.get(&self.studio).cloned();
                if studio
                    .as_ref()
                    .is_some_and(|s| s.expose() == token.expose())
                {
                    return Err(Error("STUDIO_TOKEN must differ from the chat token".into()));
                }
                #[cfg(unix)]
                let studio = if let Some(path) = &self.definition.studio_socket {
                    let verifier: Arc<dyn crate::incoming::api::http::IdentityVerifier> =
                        Arc::new(BearerIdentity {
                            studio,
                            caller: caller.clone(),
                            token: token.clone(),
                        });
                    private_studio = Some((path.clone(), verifier));
                    None
                } else {
                    studio
                };
                if studio.is_some() && !command.listen.ip().is_loopback() {
                    return Err(Error(
                        "Studio requires loopback and a distinct STUDIO_TOKEN".into(),
                    ));
                }
                Arc::new(BearerIdentity {
                    studio,
                    caller: caller.clone(),
                    token,
                })
            }
        };
        let mut api = ApiConfig::new(command.listen, identity);
        #[cfg(unix)]
        {
            api.private_studio = private_studio;
        }
        if selected.configured() {
            let store = match &services.slack_store {
                Some(store) => store.clone(),
                None if !selected.live() => Arc::new(agent360_storage::MemoryRunStore::default()),
                None => return Err(Error("Slack state storage is unavailable".into())),
            };
            api = api.with_slack_connections(connections, store);
        }
        if selected.fixture {
            self.slack.configure_fixture(
                &mut api,
                app,
                self.definition
                    .fixture
                    .as_ref()
                    .expect("fixture was validated"),
            )?;
        }
        Ok(api)
    }
}

pub fn api_requirement(condition: impl Into<String>) -> Requirement {
    Requirement::When {
        active: vec![API.into()],
        required: vec![],
        condition: condition.into(),
    }
}
