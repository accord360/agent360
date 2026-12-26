use agent360_sdk::AgentWorkspace;

pub(crate) const ID: &str = "lead-reports";
#[agent360_sdk::workspace(name=ID)]
pub(crate) fn lead_reports() -> AgentWorkspace {
    AgentWorkspace {
        id: ID,
        max_input_bytes: 512,
        max_output_bytes: 1024,
        ttl_ms: 900_000,
    }
}
