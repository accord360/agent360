use crate::agent360_src::workspaces::lead_reports;
use agent360_sdk::SandboxPolicy;

pub(crate) const ID: &str = "report-builder";
pub(crate) fn policy() -> SandboxPolicy {
    SandboxPolicy {
        id: ID,
        workspace: lead_reports::ID,
        renderer: "json-pretty-v1",
        network: false,
        timeout_ms: 1_000,
    }
}
