use super::constants::{POSTGRES, SELECT_STORAGE, SQLITE, STORAGE};
use agent360_application::settings::{
    EnvField, Profile, Requirement, Resolution, ResolvedSettings, SecretString, SettingsCatalog,
};
use agent360_core::{Error, Result, RunStore, StateStore};
use agent360_storage::{MemoryRunStore, PostgresStore, SqliteStore};
use std::{path::PathBuf, sync::Arc};

pub type LaunchStore = Arc<dyn RunStore>;

/// A host can supply separate runtime, conversation and memory capabilities.
#[derive(Clone)]
pub struct StorageServices {
    pub run_store: LaunchStore,
    pub conversation_store: Option<Arc<dyn StateStore>>,
    pub memory_store: Option<Arc<dyn StateStore>>,
    pub slack_store: Option<Arc<dyn StateStore>>,
    /// Set only when the supplied runtime and Slack stores survive a restart.
    pub durable: bool,
}

impl StorageServices {
    pub fn shared<S: RunStore + StateStore + 'static>(store: Arc<S>, durable: bool) -> Self {
        Self {
            run_store: store.clone(),
            conversation_store: Some(store.clone()),
            memory_store: Some(store.clone()),
            slack_store: Some(store),
            durable,
        }
    }
}

/// Optional state capabilities to expose when the launcher creates the store.
#[derive(Clone, Copy)]
pub struct StorageCapabilities {
    pub conversations: bool,
    pub memory: bool,
}

impl Default for StorageCapabilities {
    fn default() -> Self {
        Self {
            conversations: true,
            memory: true,
        }
    }
}

impl StorageCapabilities {
    fn apply(self, mut services: StorageServices) -> StorageServices {
        if !self.conversations {
            services.conversation_store = None;
        }
        if !self.memory {
            services.memory_store = None;
        }
        services
    }
}

pub(crate) struct StorageFields {
    sqlite: EnvField<PathBuf>,
    postgres: EnvField<String>,
    database: EnvField<String>,
    user: EnvField<String>,
    password: EnvField<SecretString>,
}

impl StorageFields {
    pub(crate) fn new(prefix: &str) -> Self {
        let name = |suffix| format!("{prefix}{suffix}");
        Self {
            sqlite: EnvField::new(
                name("DB"),
                "SQLite path. Leave both database selectors blank for memory.",
                |text| Some(PathBuf::from(text)),
            )
            .validate_override_with(|path| !path.as_os_str().is_empty()),
            postgres: EnvField::new(
                name("POSTGRES_HOST"),
                "Private PostgreSQL host. Set this or the SQLite path.",
                |text| (!text.chars().any(char::is_whitespace)).then(|| text.to_owned()),
            )
            .validate_override_with(|host| {
                !host.is_empty() && !host.chars().any(char::is_whitespace)
            }),
            database: EnvField::new(name("POSTGRES_DB"), "PostgreSQL database.", |text| {
                Some(text.to_owned())
            })
            .with_default("agent360"),
            user: EnvField::new(name("POSTGRES_USER"), "PostgreSQL user.", |text| {
                Some(text.to_owned())
            })
            .with_default("agent360"),
            password: EnvField::secret(
                name("POSTGRES_PASSWORD"),
                "Private PostgreSQL password.",
                |text| !text.trim().is_empty(),
            ),
        }
    }

    pub(crate) fn declare(&self, catalog: &mut SettingsCatalog) -> Result<()> {
        catalog.selector(STORAGE, &self.sqlite, storage_selector(SQLITE))?;
        catalog.selector(STORAGE, &self.postgres, storage_selector(POSTGRES))?;
        let optional = || postgres_requirement(false);
        catalog.declare(STORAGE, &self.database, optional())?;
        catalog.declare(STORAGE, &self.user, optional())?;
        catalog.declare(STORAGE, &self.password, postgres_requirement(true))
    }

    pub(crate) fn select(
        &self,
        profile: &mut Profile,
        resolution: &mut Resolution,
    ) -> Option<bool> {
        let sqlite = resolution.settings().get(&self.sqlite).is_some();
        let postgres = resolution.settings().get(&self.postgres).is_some();
        if sqlite && postgres {
            resolution.problem(
                STORAGE,
                self.postgres.name(),
                format!(
                    "choose either PostgreSQL or SQLite ({})",
                    self.sqlite.name()
                ),
            );
            return None;
        }
        if resolution.failed(self.postgres.name()) || resolution.failed(self.sqlite.name()) {
            return None;
        }
        if postgres {
            profile.enable(POSTGRES);
        } else if sqlite {
            profile.enable(SQLITE);
        }
        Some(sqlite || postgres)
    }

    pub(crate) fn open(
        &self,
        settings: &ResolvedSettings,
        capabilities: StorageCapabilities,
    ) -> Result<StorageServices> {
        if let Some(host) = settings.get(&self.postgres) {
            let database = settings.require(&self.database)?;
            let user = settings.require(&self.user)?;
            let password = settings.require(&self.password)?;
            let store = PostgresStore::connect_local_with_credentials(
                host,
                database,
                user,
                password.expose(),
            )
            .map_err(|_| Error("cannot initialize the configured PostgreSQL store".into()))?;
            return Ok(capabilities.apply(StorageServices::shared(Arc::new(store), true)));
        }
        if let Some(path) = settings.get(&self.sqlite) {
            if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|error| Error(error.to_string()))?;
            }
            return Ok(capabilities.apply(StorageServices::shared(
                Arc::new(SqliteStore::open(path)?),
                true,
            )));
        }
        Ok(capabilities.apply(StorageServices::shared(
            Arc::new(MemoryRunStore::default()),
            false,
        )))
    }
}

fn storage_selector(backend: &str) -> Requirement {
    Requirement::When {
        active: vec![SELECT_STORAGE.into()],
        required: vec![backend.into()],
        condition: format!("Required when {backend} is selected."),
    }
}

fn postgres_requirement(required: bool) -> Requirement {
    Requirement::When {
        active: vec![POSTGRES.into()],
        required: if required {
            vec![POSTGRES.into()]
        } else {
            vec![]
        },
        condition: if required {
            "Required when PostgreSQL is selected."
        } else {
            "Optional when PostgreSQL is selected."
        }
        .into(),
    }
}
