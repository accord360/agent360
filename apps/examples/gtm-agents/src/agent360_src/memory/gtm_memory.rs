use agent360_sdk::{AgentMemory, LongTerm, ShortTerm};

/// Keep authorized recent turns only. Never store or recall durable facts.
#[agent360_sdk::memory(name = "gtm-memory")]
pub(crate) fn gtm_memory() -> AgentMemory {
    AgentMemory::new("primary")
        .short_term(ShortTerm::history(8).thread_scoped())
        .long_term(LongTerm::off())
}
