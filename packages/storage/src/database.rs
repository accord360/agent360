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
    persistent: bool,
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
            if version > 2 {
                return Err(Error("unsupported database schema version".into()));
            }
            if version == 1 {
                connection.execute_batch("BEGIN IMMEDIATE; ALTER TABLE agent360_state RENAME TO agent360_state_v1;
                    CREATE TABLE agent360_state(state_id TEXT PRIMARY KEY NOT NULL,scope TEXT NOT NULL,key TEXT NOT NULL,revision INTEGER NOT NULL CHECK(revision>0),value TEXT NOT NULL,UNIQUE(scope,key));
                    INSERT INTO agent360_state(state_id,scope,key,revision,value) SELECT json_array(scope,key),scope,key,revision,value FROM agent360_state_v1;
                    DROP TABLE agent360_state_v1; COMMIT;").map_err(err)?;
            }
            connection
                .execute_batch(constants::SQLITE_MIGRATION)
                .map_err(err)?;
            Ok(Self {
                persistent: connection
                    .path()
                    .is_some_and(|s| !s.is_empty() && s != ":memory:"),
                connection: Mutex::new(connection),
            })
        })
    }
}
impl StateStore for SqliteStore {
    fn capabilities(&self) -> agent360_core::StoreCaps {
        agent360_core::StoreCaps {
            persistent: self.persistent,
            fenced_revisions: true,
        }
    }
    fn commit_before(
        &self,
        scope: &str,
        key: &str,
        revision: u64,
        until_ms: u64,
        value: Value,
    ) -> Result<u64> {
        let old = i64::try_from(revision).map_err(err)?;
        let until = i64::try_from(until_ms).map_err(err)?;
        let text = serde_json::to_string(&value).map_err(err)?;
        let db = self.connection.lock().map_err(err)?;
        let count=db.execute("UPDATE agent360_state SET revision=revision+1,value=?1 WHERE scope=?2 AND key=?3 AND revision=?4 AND CAST(unixepoch('subsec')*1000 AS INTEGER) < ?5",(&text,scope,key,old,until)).map_err(err)?;

        if count != 1 {
            return Err(Error("expired or stale checkpoint".into()));
        }
        Ok(revision + 1)
    }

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
            let state_id = serde_json::to_string(&(scope, key)).map_err(err)?;
            let connection = self.connection.lock().map_err(err)?;
            let tx = crate::services::applies(scope)
                .then(|| connection.unchecked_transaction())
                .transpose()
                .map_err(err)?;
            let count=match expected {
            None=>connection.execute("INSERT INTO agent360_state(scope,key,revision,value,state_id) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(scope,key) DO NOTHING",(scope,key,revision as i64,&text,&state_id)),
            Some(old)=>connection.execute("UPDATE agent360_state SET revision=?3,value=?4 WHERE scope=?1 AND key=?2 AND revision=?5",(scope,key,revision as i64,&text,old as i64)),
        }.map_err(err)?;
            if count != 1 {
                return Err(Error("stale state revision".into()));
            }
            if let Some(tx) = tx {
                crate::services::sqlite(&tx, key, &value)?;
                tx.commit().map_err(err)?;
            }
            Ok(revision)
        })
    }
}

pub struct PostgresStore {
    pub(crate) client: Mutex<postgres::Client>,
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
            let mut config = postgres::Config::new();
            if let Ok(address) = host.parse::<std::net::SocketAddr>() {
                config.host(&address.ip().to_string()).port(address.port());
            } else {
                config.host(host);
            }
            let client = config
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
    fn capabilities(&self) -> agent360_core::StoreCaps {
        agent360_core::StoreCaps {
            persistent: true,
            fenced_revisions: true,
        }
    }
    fn commit_before(
        &self,
        scope: &str,
        key: &str,
        revision: u64,
        until_ms: u64,
        value: Value,
    ) -> Result<u64> {
        let old = i64::try_from(revision).map_err(err)?;
        let until = i64::try_from(until_ms).map_err(err)?;
        let text = serde_json::to_string(&value).map_err(err)?;
        let mut db = self.client.lock().map_err(err)?;
        let mut tx = db.transaction().map_err(err)?;
        tx.query_opt(
            "SELECT revision FROM agent360_state WHERE scope=$1 AND key=$2 FOR UPDATE",
            &[&scope, &key],
        )
        .map_err(err)?;
        let count=tx.execute("UPDATE agent360_state SET revision=revision+1,value=$1 WHERE scope=$2 AND key=$3 AND revision=$4 AND (extract(epoch FROM clock_timestamp())*1000)::bigint < $5",&[&text,&scope,&key,&old,&until]).map_err(err)?;
        tx.commit().map_err(err)?;

        if count != 1 {
            return Err(Error("expired or stale checkpoint".into()));
        }
        Ok(revision + 1)
    }

    fn catalog(&self) -> Option<&dyn agent360_core::catalog::CatalogStore> {
        Some(self)
    }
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
            let state_id = serde_json::to_string(&(scope, key)).map_err(err)?;
            let mut client = self.client.lock().map_err(err)?;
            let mut tx = client.transaction().map_err(err)?;
            let count=match expected {
            None=>tx.execute("INSERT INTO agent360_state(scope,key,revision,value,state_id) VALUES($1,$2,$3,$4,$5) ON CONFLICT(scope,key) DO NOTHING",&[&scope,&key,&revision,&text,&state_id]),
            Some(old)=>tx.execute("UPDATE agent360_state SET revision=$3,value=$4 WHERE scope=$1 AND key=$2 AND revision=$5",&[&scope,&key,&revision,&text,&(old as i64)]),
        }.map_err(err)?;
            if count != 1 {
                return Err(Error("stale state revision".into()));
            }
            if crate::services::applies(scope) {
                crate::services::postgres(&mut tx, key, &value)?;
            }
            tx.commit().map_err(err)?;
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

#[cfg(test)]
mod migration_tests {
    use super::*;
    use serde_json::json;

    fn old_run(id: &str, parent: Option<&str>) -> Value {
        json!({"id":id,"workflow":"daily","release":"v1","status":"queued","context":{"application":"app","caller":"scheduler","parent_run":parent,"user_id":"user-1"}})
    }
    #[test]
    fn sqlite_v1_migrates_named_ids_and_backfills_users_and_run_tree() {
        let path = std::env::temp_dir().join(format!(
            "agent360-migration-{}.sqlite",
            agent360_core::telemetry::TraceContext::fresh().trace_id
        ));
        let legacy_user = json!({"id":"user-1","application":"app","principal":"owner"});
        {
            let old = rusqlite::Connection::open(&path).unwrap();
            old.execute_batch("CREATE TABLE agent360_state(scope TEXT NOT NULL,key TEXT NOT NULL,revision INTEGER NOT NULL,value TEXT NOT NULL,PRIMARY KEY(scope,key));PRAGMA user_version=1;").unwrap();
            for (scope, key, value) in [
                ("runtime_users", "user", legacy_user.clone()),
                ("execution:app", "root", old_run("root", None)),
                ("execution:app", "child", old_run("child", Some("root"))),
            ] {
                old.execute(
                    "INSERT INTO agent360_state VALUES(?1,?2,7,?3)",
                    (scope, key, value.to_string()),
                )
                .unwrap();
            }
        }
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.load("runtime_users", "user").unwrap().unwrap().value,
            legacy_user
        );
        assert_eq!(
            store
                .load("execution:app", "root")
                .unwrap()
                .unwrap()
                .revision,
            7
        );
        {
            let db = store.connection.lock().unwrap();
            assert_eq!(
                db.query_row("SELECT user_id FROM users", [], |r| r.get::<_, String>(0))
                    .unwrap(),
                "user-1"
            );
            assert_eq!(
                db.query_row(
                    "SELECT parent_run_id FROM workflow_runs WHERE workflow_run_id='child'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                "root"
            );
            for (table, column) in [
                ("agent360_state", "state_id"),
                ("users", "user_id"),
                ("triggered_workflows", "triggered_workflow_id"),
                ("workflow_runs", "workflow_run_id"),
            ] {
                let mut stmt = db.prepare(&format!("PRAGMA table_info({table})")).unwrap();
                let columns = stmt
                    .query_map([], |r| r.get::<_, String>(1))
                    .unwrap()
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .unwrap();
                assert!(columns.contains(&column.to_owned()));
                assert!(!columns.contains(&"id".into()));
            }
        }
        let mut updated = old_run("child", Some("root"));
        updated["status"] = json!("succeeded");
        store
            .compare_exchange("execution:app", "child", Some(7), updated.clone())
            .unwrap();
        assert!(
            store
                .compare_exchange("execution:app", "child", Some(7), old_run("child", None))
                .is_err()
        );
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row(
                    "SELECT status FROM workflow_runs WHERE workflow_run_id='child'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "succeeded"
        );
        store.compare_exchange("triggered_workflows","trigger",None,json!({"triggered_workflow_id":"trigger-1","definition":{"application":"app","trigger":"daily","target":null,"workflow":"daily","release":"v1"}})).unwrap();
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row(
                    "SELECT triggered_workflow_id FROM triggered_workflows",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "trigger-1"
        );
        // A failed projection must roll back its source write too.
        assert!(
            store
                .compare_exchange(
                    "runtime_users",
                    "duplicate",
                    None,
                    json!({"user_id":"user-1","application":"other","principal":"other"})
                )
                .is_err()
        );
        assert!(store.load("runtime_users", "duplicate").unwrap().is_none());
        drop(store);
        let reopened = SqliteStore::open(&path).unwrap();
        assert_eq!(
            reopened
                .load("execution:app", "child")
                .unwrap()
                .unwrap()
                .value,
            updated
        );
        drop(reopened);
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod postgres_migration_tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[ignore = "requires an explicitly disposable AGENT360_TEST_POSTGRES database"]
    fn postgres_v1_migration_projects_named_ids_and_parent_tree_atomically() {
        let dsn = std::env::var("AGENT360_TEST_POSTGRES").expect("set disposable test database");
        let mut client = postgres::Client::connect(&dsn, postgres::NoTls).unwrap();
        client.batch_execute("CREATE TABLE agent360_schema(version BIGINT PRIMARY KEY);INSERT INTO agent360_schema VALUES(1);CREATE TABLE agent360_state(scope TEXT NOT NULL,key TEXT NOT NULL,revision BIGINT NOT NULL,value TEXT NOT NULL,PRIMARY KEY(scope,key));").unwrap();
        let user = json!({"id":"user-1","application":"app","principal":"owner"});
        let run = json!({"id":"child","workflow":"daily","release":"v1","status":"queued","context":{"application":"app","caller":"scheduler","parent_run":"root","user_id":"user-1"}});
        for (scope, key, value) in [
            ("runtime_users", "user", user.clone()),
            ("execution:app", "child", run.clone()),
        ] {
            client
                .execute(
                    "INSERT INTO agent360_state VALUES($1,$2,7,$3)",
                    &[&scope, &key, &value.to_string()],
                )
                .unwrap();
        }
        let store = PostgresStore::from_client(client).unwrap();
        assert_eq!(
            store.load("runtime_users", "user").unwrap().unwrap().value,
            user
        );
        assert_eq!(
            store
                .load("execution:app", "child")
                .unwrap()
                .unwrap()
                .revision,
            7
        );
        {
            let mut db = store.client.lock().unwrap();
            assert_eq!(
                db.query_one("SELECT user_id FROM users", &[])
                    .unwrap()
                    .get::<_, String>(0),
                "user-1"
            );
            assert_eq!(
                db.query_one("SELECT parent_run_id FROM workflow_runs", &[])
                    .unwrap()
                    .get::<_, String>(0),
                "root"
            );
            assert_eq!(
                db.query_one("SELECT schema_id,version FROM agent360_schema", &[])
                    .unwrap()
                    .get::<_, i64>(1),
                2
            );
        }
        let mut updated = run;
        updated["status"] = json!("succeeded");
        store
            .compare_exchange("execution:app", "child", Some(7), updated)
            .unwrap();
        assert!(
            store
                .compare_exchange("runtime_users", "duplicate", None, user)
                .is_err()
        );
        assert!(store.load("runtime_users", "duplicate").unwrap().is_none());
        store.compare_exchange("triggered_workflows","trigger",None,json!({"triggered_workflow_id":"trigger-1","definition":{"application":"app","trigger":"daily","workflow":"daily","target":null,"release":"v1"}})).unwrap();
        {
            let mut db = store.client.lock().unwrap();
            assert_eq!(
                db.query_one("SELECT status FROM workflow_runs", &[])
                    .unwrap()
                    .get::<_, String>(0),
                "succeeded"
            );
            assert_eq!(
                db.query_one("SELECT triggered_workflow_id FROM triggered_workflows", &[])
                    .unwrap()
                    .get::<_, String>(0),
                "trigger-1"
            );
        }
        drop(store);
        let reopened = PostgresStore::connect_local(&dsn).unwrap();
        assert_eq!(
            reopened
                .load("execution:app", "child")
                .unwrap()
                .unwrap()
                .revision,
            8
        );
    }
}
