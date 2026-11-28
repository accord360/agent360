use crate::constants::HR_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming HR question before the configured answer step.
#[agent360_sdk::workflow(name = HR_FLOW)]
pub(crate) fn hr_flow(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank HR question is required".into()));
    }
    Ok(input)
}
