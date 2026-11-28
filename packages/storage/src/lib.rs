//! Process-local storage for demos. Dropping this store loses all records.
use agent360_contracts::{Error, Result, RunRecord, RunStatus, RunStore, SCHEMA_VERSION};
use std::{collections::HashMap, sync::Mutex};

#[derive(Default)]
pub struct MemoryRunStore {
    runs: Mutex<HashMap<String, RunRecord>>,
}
impl MemoryRunStore {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, RunRecord>>> {
        self.runs
            .lock()
            .map_err(|_| Error("run store lock poisoned".into()))
    }
}
impl RunStore for MemoryRunStore {
    fn create(&self, run: RunRecord) -> Result<()> {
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
    }
    fn get(&self, id: &str) -> Result<RunRecord> {
        self.lock()?
            .get(id)
            .cloned()
            .ok_or_else(|| Error(format!("run not found: {id}")))
    }
    fn save(&self, expected_sequence: u64, run: RunRecord) -> Result<()> {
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
            || run.input != current.input
        {
            return Err(Error("stale or invalid run update".into()));
        }
        runs.insert(run.id.clone(), run);
        Ok(())
    }
}
