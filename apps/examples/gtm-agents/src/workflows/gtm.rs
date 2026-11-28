use crate::constants::GTM_FLOW;
use agent360_sdk::{Error, Result};

/// Validate an incoming gtm request before the configured answer step.
#[agent360_sdk::workflow(name = GTM_FLOW)]
pub(crate) fn gtm_flow(input: String) -> Result<String> {
    if input.trim().is_empty() {
        return Err(Error("a nonblank gtm request is required".into()));
    }
    Ok(input)
}
