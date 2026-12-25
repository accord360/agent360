use agent360_sdk::RuntimeWorkspace;

pub(crate) const ID: &str = "lead-reports";
pub(crate) fn workspace() -> RuntimeWorkspace {
    RuntimeWorkspace {
        id: ID,
        max_input_bytes: 512,
        max_output_bytes: 1024,
        ttl_ms: 900_000,
    }
}
