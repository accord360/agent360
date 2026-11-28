//! Transport-neutral API facade. No HTTP listener, authentication or remote access yet.
use agent360_contracts::{API_VERSION, Result, RunRecord, RunStore};

pub const RUNS_ROUTE: &str = "/v1/runs";
pub struct RunApi<'a, S> {
    store: &'a S,
}
impl<'a, S: RunStore> RunApi<'a, S> {
    pub fn new(store: &'a S) -> Self {
        Self { store }
    }
    pub fn version(&self) -> &'static str {
        API_VERSION
    }
    pub fn get_run(&self, id: &str) -> Result<RunRecord> {
        self.store.get(id)
    }
}
