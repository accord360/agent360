//! Process-local storage for demos. Dropping this store loses all records.
use agent360_core::{Error, Result, RunRecord, RunStatus, RunStore, SCHEMA_VERSION};
use std::{collections::HashMap, sync::Mutex};

#[derive(Default)]
pub struct MemoryRunStore {
    runs: Mutex<HashMap<String, RunRecord>>,
    states: Mutex<HashMap<(String, String), agent360_core::VersionedState>>,
}
impl MemoryRunStore {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, RunRecord>>> {
        self.runs
            .lock()
            .map_err(|_| Error("run store lock poisoned".into()))
    }
}
impl RunStore for MemoryRunStore {
    fn state_store(&self) -> Option<&dyn agent360_core::StateStore> {
        Some(self)
    }
    fn create(&self, run: RunRecord) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_WRITE, || {
            let mut runs = self.lock()?;
            if runs.contains_key(&run.id) {
                return Err(Error("run already exists".into()));
            }
            if run.schema_version != SCHEMA_VERSION
                || run.status != RunStatus::Queued
                || run.events.len() != 1
                || run.events[0].sequence != 1
                || run.events[0].status != RunStatus::Queued
            {
                return Err(Error("invalid initial run".into()));
            }
            runs.insert(run.id.clone(), run);
            Ok(())
        })
    }
    fn get(&self, id: &str) -> Result<RunRecord> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            self.lock()?
                .get(id)
                .cloned()
                .ok_or_else(|| Error(format!("run not found: {id}")))
        })
    }
    fn save(&self, expected_sequence: u64, run: RunRecord) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_WRITE, || {
            let mut runs = self.lock()?;
            let current = runs
                .get(&run.id)
                .ok_or_else(|| Error(format!("run not found: {}", run.id)))?;
            let current_sequence = current.events.last().map(|e| e.sequence).unwrap_or(0);
            let history_matches = run.events.len() == current.events.len() + 1
                && run
                    .events
                    .iter()
                    .zip(&current.events)
                    .all(|(a, b)| a.sequence == b.sequence && a.status == b.status);
            let next_matches = run
                .events
                .last()
                .is_some_and(|e| e.sequence == expected_sequence + 1 && e.status == run.status);
            if current_sequence != expected_sequence
                || !history_matches
                || !next_matches
                || run.schema_version != current.schema_version
                || run.release_pin != current.release_pin
                || run.input != current.input
            {
                return Err(Error("stale or invalid run update".into()));
            }
            runs.insert(run.id.clone(), run);
            Ok(())
        })
    }
}

impl agent360_core::StateStore for MemoryRunStore {
    fn list(&self, scope: &str) -> Result<Vec<(String, agent360_core::VersionedState)>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            let mut entries: Vec<_> = self
                .states
                .lock()
                .map_err(|_| Error("state lock poisoned".into()))?
                .iter()
                .filter(|((namespace, _), _)| namespace == scope)
                .map(|((_, key), state)| (key.clone(), state.clone()))
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(entries)
        })
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<agent360_core::VersionedState>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_READ, || {
            Ok(self
                .states
                .lock()
                .map_err(|_| Error("state lock poisoned".into()))?
                .get(&(scope.into(), key.into()))
                .cloned())
        })
    }
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        expected: Option<u64>,
        value: serde_json::Value,
    ) -> Result<u64> {
        agent360_core::telemetry::observe(agent360_core::telemetry::STORAGE_WRITE, || {
            let mut states = self
                .states
                .lock()
                .map_err(|_| Error("state lock poisoned".into()))?;
            let pair = (scope.into(), key.into());
            if states.get(&pair).map(|s| s.revision) != expected {
                return Err(Error("stale state revision".into()));
            }
            let revision = expected
                .unwrap_or(0)
                .checked_add(1)
                .ok_or_else(|| Error("revision overflow".into()))?;
            states.insert(pair, agent360_core::VersionedState { revision, value });
            Ok(revision)
        })
    }
}

fn validate_initial(run: &RunRecord) -> Result<()> {
    if run.schema_version != SCHEMA_VERSION
        || run.status != RunStatus::Queued
        || run.events.len() != 1
        || run.events[0].sequence != 1
        || run.events[0].status != RunStatus::Queued
    {
        return Err(Error("invalid initial run".into()));
    }
    Ok(())
}
fn validate_update(current: &RunRecord, run: &RunRecord, sequence: u64) -> Result<()> {
    if current.events.last().map(|e| e.sequence) != Some(sequence)
        || run.events.len() != current.events.len() + 1
        || !run
            .events
            .iter()
            .zip(&current.events)
            .all(|(a, b)| a.sequence == b.sequence && a.status == b.status)
        || !run
            .events
            .last()
            .is_some_and(|e| e.sequence == sequence + 1 && e.status == run.status)
        || run.schema_version != current.schema_version
        || run.release_pin != current.release_pin
        || run.input != current.input
    {
        return Err(Error("stale or invalid run update".into()));
    }
    Ok(())
}
mod database;
mod services;
pub use database::{PostgresStore, SqliteStore};

mod constants;

mod catalog;
