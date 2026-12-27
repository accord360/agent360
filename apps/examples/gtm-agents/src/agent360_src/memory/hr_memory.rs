use agent360_sdk::{AgentMemory, LongTerm, ShortTerm};

/// Keep authorized recent turns only. Never store or recall durable facts.
#[agent360_sdk::memory(name = "hr-memory")]
pub(crate) fn hr_memory() -> AgentMemory {
    AgentMemory::new("primary")
        .short_term(ShortTerm::history(8))
        .long_term(LongTerm::off())
}
