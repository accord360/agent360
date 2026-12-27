use agent360_sdk::prelude::*;
#[observability(name = "local")]
pub fn local() -> Observability {
    Observability::new()
}
