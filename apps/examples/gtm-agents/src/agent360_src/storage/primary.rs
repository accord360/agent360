//! Named project store. Durable connections are supplied only by the launcher.
use agent360_sdk::{MemoryRunStore, ProjectStorage, StorageCapabilities};
pub(crate) const fn storage() -> ProjectStorage {
    ProjectStorage {
        id: "primary",
        capabilities: StorageCapabilities {
            conversations: true,
            memory: true,
        },
        offline: || Ok(MemoryRunStore::default()),
    }
}
