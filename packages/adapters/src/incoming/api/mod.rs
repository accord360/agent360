//! Reusable application API, Axum server and chat adapters.
use agent360_application::{Application, ComponentInfo};
use agent360_core::{API_VERSION, Result, RunRecord, RunStore};

pub const RUNS_ROUTE: &str = "/v1/runs";

/// Borrows the same application root used by library or CLI entry points.
/// The resource lifetime belongs to the application, not the transport adapter.
pub struct RunApi<'app, 'resources, S> {
    app: &'app Application<'resources, S>,
}
impl<'app, 'resources, S: RunStore> RunApi<'app, 'resources, S> {
    pub fn new(app: &'app Application<'resources, S>) -> Self {
        Self { app }
    }
    pub fn version(&self) -> &'static str {
        API_VERSION
    }
    pub fn components(&self) -> Vec<ComponentInfo<'_>> {
        self.app.components()
    }
    pub fn run(&self, key: &str, run_id: &str, input: &str) -> Result<RunRecord> {
        self.app.run(key, run_id, input)
    }
    pub fn get_workflow_run(&self, id: &str) -> Result<agent360_application::GraphRun> {
        self.app.graph_run(id)
    }
    pub fn get_run(&self, id: &str) -> Result<RunRecord> {
        self.app.get_run(id)
    }
}

pub use crate::constants;
pub mod http;
pub mod slack;
pub mod slack_auth;
pub mod socket_mode;

pub mod slack_manifest;

pub mod slack_connection;
pub(crate) mod surface_store;

mod progress;
