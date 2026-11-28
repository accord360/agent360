//! Supplied database adapters. Tables contain versioned state, never workflow code.
use crate::constants;
use agent360_core::{Error, Result, RunRecord, RunStore, StateStore, VersionedState};
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::{path::Path, sync::Mutex};
fn err(error: impl std::fmt::Display) -> Error {
    Error(error.to_string())
}

pub struct SqliteStore {
    connection: Mutex<rusqlite::Connection>,
}
impl SqliteStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_OPEN, || {
            let connection = rusqlite::Connection::open(path).map_err(err)?;
            connection
                .busy_timeout(std::time::Duration::from_secs(
                    constants::BUSY_TIMEOUT_SECONDS,
                ))
                .map_err(err)?;
            let version: i64 = connection
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .map_err(err)?;
            if version > 1 {
                return Err(Error("unsupported database schema version".into()));
            }
            connection
                .execute_batch(constants::SQLITE_MIGRATION)
                .map_err(err)?;
            Ok(Self {
                connection: Mutex::new(connection),
            })
        })
    }
}
impl StateStore for SqliteStore {
    fn list(&self, scope: &str) -> Result<Vec<(String, VersionedState)>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            let connection = self.connection.lock().map_err(err)?;
            let mut statement = connection
                .prepare(
                    "SELECT key,revision,value FROM agent360_state WHERE scope=?1 ORDER BY key",
                )
                .map_err(err)?;
            let rows = statement
                .query_map([scope], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(err)?;
            rows.map(|row| {
                let (key, revision, value) = row.map_err(err)?;
                Ok((
                    key,
                    VersionedState {
                        revision: revision as u64,
                        value: serde_json::from_str(&value).map_err(err)?,
                    },
                ))
            })
            .collect()
        })
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<VersionedState>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            let connection = self.connection.lock().map_err(err)?;
            let result: Option<(i64, String)> = connection
                .query_row(
                    "SELECT revision, value FROM agent360_state WHERE scope=?1 AND key=?2",
                    (scope, key),
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(err)?;
            result
                .map(|(revision, value)| {
                    Ok(VersionedState {
                        revision: revision as u64,
                        value: serde_json::from_str(&value).map_err(err)?,
                    })
                })
                .transpose()
        })
    }
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        expected: Option<u64>,
        value: Value,
    ) -> Result<u64> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_WRITE, || {
            let revision = expected
                .unwrap_or(0)
                .checked_add(1)
                .filter(|r| *r <= i64::MAX as u64)
                .ok_or_else(|| Error("revision overflow".into()))?;
            let text = serde_json::to_string(&value).map_err(err)?;
            let connection = self.connection.lock().map_err(err)?;
            let count=match expected {
            None=>connection.execute("INSERT OR IGNORE INTO agent360_state(scope,key,revision,value) VALUES(?1,?2,?3,?4)",(scope,key,revision as i64,&text)),
            Some(old)=>connection.execute("UPDATE agent360_state SET revision=?3,value=?4 WHERE scope=?1 AND key=?2 AND revision=?5",(scope,key,revision as i64,&text,old as i64)),
        }.map_err(err)?;
            if count != 1 {
                return Err(Error("stale state revision".into()));
            }
            Ok(revision)
        })
    }
}

pub struct PostgresStore {
    client: Mutex<postgres::Client>,
}
impl PostgresStore {
    /// Supply a client configured by the application, including its TLS choice.
    pub fn from_client(mut client: postgres::Client) -> Result<Self> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_OPEN, || {
            client
                .batch_execute(constants::POSTGRES_MIGRATION)
                .map_err(err)?;
            Ok(Self {
                client: Mutex::new(client),
            })
        })
    }
    /// Explicit no-TLS connector for a trusted local test/development database.
    pub fn connect_local(configuration: &str) -> Result<Self> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_OPEN, || {
            Self::from_client(
                postgres::Client::connect(configuration, postgres::NoTls).map_err(err)?,
            )
        })
    }

    /// Explicit no-TLS connector for a private development database network.
    pub fn connect_local_with_credentials(
        host: &str,
        database: &str,
        user: &str,
        password: &str,
    ) -> Result<Self> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_OPEN, || {
            let client = postgres::Config::new()
                .host(host)
                .dbname(database)
                .user(user)
                .password(password)
                .connect(postgres::NoTls)
                .map_err(err)?;
            Self::from_client(client)
        })
    }
}
impl StateStore for PostgresStore {
    fn list(&self, scope: &str) -> Result<Vec<(String, VersionedState)>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            self.client
                .lock()
                .map_err(err)?
                .query(
                    "SELECT key,revision,value FROM agent360_state WHERE scope=$1 ORDER BY key",
                    &[&scope],
                )
                .map_err(err)?
                .into_iter()
                .map(|row| {
                    let key: String = row.get(0);
                    let revision: i64 = row.get(1);
                    let value: String = row.get(2);
                    Ok((
                        key,
                        VersionedState {
                            revision: revision as u64,
                            value: serde_json::from_str(&value).map_err(err)?,
                        },
                    ))
                })
                .collect()
        })
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<VersionedState>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            let mut client = self.client.lock().map_err(err)?;
            let row = client
                .query_opt(
                    "SELECT revision,value FROM agent360_state WHERE scope=$1 AND key=$2",
                    &[&scope, &key],
                )
                .map_err(err)?;
            row.map(|row| {
                let revision: i64 = row.get(0);
                let value: String = row.get(1);
                Ok(VersionedState {
                    revision: revision as u64,
                    value: serde_json::from_str(&value).map_err(err)?,
                })
            })
            .transpose()
        })
    }
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        expected: Option<u64>,
        value: Value,
    ) -> Result<u64> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_WRITE, || {
            let revision = expected
                .unwrap_or(0)
                .checked_add(1)
                .filter(|r| *r <= i64::MAX as u64)
                .ok_or_else(|| Error("revision overflow".into()))?
                as i64;
            let text = serde_json::to_string(&value).map_err(err)?;
            let mut client = self.client.lock().map_err(err)?;
            let count=match expected {
            None=>client.execute("INSERT INTO agent360_state(scope,key,revision,value) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&scope,&key,&revision,&text]),
            Some(old)=>client.execute("UPDATE agent360_state SET revision=$3,value=$4 WHERE scope=$1 AND key=$2 AND revision=$5",&[&scope,&key,&revision,&text,&(old as i64)]),
        }.map_err(err)?;
            if count != 1 {
                return Err(Error("stale state revision".into()));
            }
            Ok(revision as u64)
        })
    }
}
macro_rules! run_store {
    ($name:ty) => {
        impl RunStore for $name {
            fn state_store(&self) -> Option<&dyn StateStore> {
                Some(self)
            }
            fn create(&self, run: RunRecord) -> Result<()> {
                crate::validate_initial(&run)?;
                self.compare_exchange(
                    "legacy_runs",
                    &run.id,
                    None,
                    serde_json::to_value(&run).map_err(err)?,
                )?;
                Ok(())
            }
            fn get(&self, id: &str) -> Result<RunRecord> {
                let saved = self
                    .load("legacy_runs", id)?
                    .ok_or_else(|| Error(format!("run not found: {id}")))?;
                serde_json::from_value(saved.value).map_err(err)
            }
            fn save(&self, sequence: u64, run: RunRecord) -> Result<()> {
                let saved = self
                    .load("legacy_runs", &run.id)?
                    .ok_or_else(|| Error("run not found".into()))?;
                let previous: RunRecord = serde_json::from_value(saved.value).map_err(err)?;
                crate::validate_update(&previous, &run, sequence)?;
                self.compare_exchange(
                    "legacy_runs",
                    &run.id,
                    Some(saved.revision),
                    serde_json::to_value(&run).map_err(err)?,
                )?;
                Ok(())
            }
        }
    };
}
run_store!(SqliteStore);
run_store!(PostgresStore);
