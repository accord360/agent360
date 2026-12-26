use crate::agent360_src::workspaces::lead_reports;
use agent360_sdk::Sandbox;

pub(crate) const ID: &str = "report-builder";
#[agent360_sdk::sandbox(name=ID)]
pub(crate) fn report_builder() -> Sandbox {
    Sandbox {
        id: ID,
        workspace: lead_reports::ID,
        renderer: "json-pretty-v1",
        network: false,
        timeout_ms: 1_000,
    }
}
