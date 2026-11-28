//! Native GPUI Studio direction: separate API client, never a database writer.
//! This crate contains only view data; no GPUI dependency or desktop window yet.
use agent360_contracts::{RunRecord, RunStatus};

pub const RUNS_ROUTE: &str = agent360_server::RUNS_ROUTE;

#[derive(Debug, Clone)]
pub struct StudioConnection {
    pub runtime_url: String,
}
impl Default for StudioConnection {
    fn default() -> Self {
        Self {
            runtime_url: "http://127.0.0.1:3600".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunSummary {
    pub id: String,
    pub status: RunStatus,
    pub event_cursor: u64,
}
impl From<&RunRecord> for RunSummary {
    fn from(run: &RunRecord) -> Self {
        Self {
            id: run.id.clone(),
            status: run.status,
            event_cursor: run.events.last().map(|e| e.sequence).unwrap_or(0),
        }
    }
}
