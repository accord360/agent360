use agent360_sdk::ProjectMemory;

/// Only authorized recent turns. No persistent facts, embeddings or automatic writes.
pub(crate) fn memory() -> ProjectMemory {
    ProjectMemory::new("hr-memory", "primary").history(8)
}
