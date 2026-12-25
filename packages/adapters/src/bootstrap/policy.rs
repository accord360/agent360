//! Portable policy and host-only adapter bindings. No resolved values enter the catalog.
use super::StorageServices;
use agent360_core::{Error, Result};
use agent360_storage::{MemoryRunStore, PostgresStore, SqliteStore};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum StorageRole {
    Runs,
    Conversations,
    Memory,
    Slack,
    Tables,
    Artifacts,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum Adapter {
    Fixture,
    Sqlite,
    Postgres,
    Supplied,
}

/// Supplied stores remain owned by the host. Credentials are borrowed for construction only.
pub enum StoreBinding<'a> {
    Fixture,
    Sqlite(&'a Path),
    Postgres {
        host: &'a str,
        database: &'a str,
        user: &'a str,
        password: &'a str,
    },
    Supplied(&'a StorageServices),
}
fn invalid() -> Error {
    Error("storage binding unavailable or incompatible".into())
}
impl StoreBinding<'_> {
    pub fn adapter(&self) -> Adapter {
        match self {
            Self::Fixture => Adapter::Fixture,
            Self::Sqlite(_) => Adapter::Sqlite,
            Self::Postgres { .. } => Adapter::Postgres,
            Self::Supplied(_) => Adapter::Supplied,
        }
    }
    /// Explicit adapter primitives shared by application factories and legacy hosts.
    pub fn construct(self, fixture: fn() -> Result<MemoryRunStore>) -> Result<StorageServices> {
        match self {
            Self::Fixture => Ok(StorageServices::shared(Arc::new(fixture()?), false)),
            Self::Supplied(s) => Ok(s.clone()),
            Self::Sqlite(path) => {
                if path.as_os_str().is_empty()
                    || path == Path::new(":memory:")
                    || path.to_string_lossy().starts_with("file:")
                {
                    return Err(invalid());
                }
                if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(parent).map_err(|_| invalid())?;
                }
                let store = SqliteStore::open(path)
                    .map_err(|_| Error("cannot initialize the configured SQLite store".into()))?;
                Ok(StorageServices::shared(Arc::new(store), true))
            }
            Self::Postgres {
                host,
                database,
                user,
                password,
            } => {
                let store =
                    PostgresStore::connect_local_with_credentials(host, database, user, password)
                        .map_err(|_| {
                        Error("cannot initialize the configured PostgreSQL store".into())
                    })?;
                Ok(StorageServices::shared(Arc::new(store), true))
            }
        }
    }
}
#[derive(Clone, Copy, Serialize)]
pub struct StoragePlan {
    pub id: &'static str,
    pub roles: &'static [(StorageRole, &'static str)],
    pub adapters: &'static [Adapter],
    pub require_durable: bool,
    pub artifact_retention_seconds: u64,
    #[serde(skip)]
    pub build: fn(StoreBinding<'_>) -> Result<StorageServices>,
}
fn logical(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
impl StoragePlan {
    pub fn validate(&self) -> Result<()> {
        let roles: BTreeMap<_, _> = self.roles.iter().copied().collect();
        if !logical(self.id)
            || roles.len() != self.roles.len()
            || roles.get(&StorageRole::Runs) != Some(&self.id)
            || self.adapters.is_empty()
            || self.adapters.iter().collect::<BTreeSet<_>>().len() != self.adapters.len()
            || self.roles.iter().any(|(_, id)| !logical(id))
            || !(1..=31_536_000).contains(&self.artifact_retention_seconds)
        {
            return Err(invalid());
        }
        Ok(())
    }
    pub fn schema(&self) -> Result<Value> {
        self.validate()?;
        let roles: BTreeMap<_, _> = self.roles.iter().copied().collect();
        Ok(json!({"type":"object","properties":{
            "roles":{"const":roles},"adapters":{"const":self.adapters},
            "require_durable":{"const":self.require_durable},
            "artifact_retention_seconds":{"const":self.artifact_retention_seconds},
        }}))
    }
    /// Resolve all roles before installing anything. Dropping this staging map
    /// releases only the references acquired for this attempt.
    pub fn activate(
        &self,
        mut bindings: BTreeMap<&str, StoreBinding<'_>>,
        live: bool,
    ) -> Result<StorageServices> {
        self.validate()?;
        let required: BTreeSet<_> = self.roles.iter().map(|(_, k)| *k).collect();
        if !required.iter().copied().eq(bindings.keys().copied())
            || bindings.values().any(|b| {
                !self.adapters.contains(&b.adapter())
                    || ((live || self.require_durable) && matches!(b, StoreBinding::Fixture))
            })
        {
            return Err(invalid());
        }
        let mut opened = BTreeMap::new();
        for id in required {
            let binding = bindings.remove(id).ok_or_else(invalid)?;
            let durable = live
                || self.require_durable
                || matches!(
                    binding,
                    StoreBinding::Sqlite(_) | StoreBinding::Postgres { .. }
                );
            let store = (self.build)(binding).map_err(|_| invalid())?;
            if durable && !store.durable {
                return Err(invalid());
            }
            opened.insert(id, store);
        }
        let mut result = StorageServices {
            run_store: opened[self.id].run_store.clone(),
            conversation_store: None,
            memory_store: None,
            slack_store: None,
            tables: None,
            artifacts: None,
            durable: true,
        };
        for &(role, id) in self.roles {
            let s = &opened[id];
            let cap = match role {
                StorageRole::Runs => s.run_store.state_store(),
                StorageRole::Memory => {
                    result.memory_store = s.memory_store.clone();
                    s.memory_store.as_deref()
                }
                StorageRole::Conversations => {
                    result.conversation_store = s.conversation_store.clone();
                    s.conversation_store.as_deref()
                }
                StorageRole::Tables => {
                    result.tables = s.tables.clone();
                    s.tables.as_deref()
                }
                StorageRole::Artifacts => {
                    result.artifacts = s.artifacts.clone();
                    s.artifacts.as_deref()
                }
                StorageRole::Slack => {
                    result.slack_store = s.slack_store.clone();
                    s.slack_store.as_deref()
                }
            }
            .ok_or_else(invalid)?
            .capabilities();
            if s.durable && (!cap.persistent || !cap.fenced_revisions) {
                return Err(invalid());
            }
            result.durable &= s.durable && cap.persistent;
        }
        if live && result.slack_store.is_none() {
            return Err(invalid());
        }
        Ok(result)
    }
}
