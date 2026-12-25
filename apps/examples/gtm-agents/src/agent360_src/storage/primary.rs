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

use agent360_sdk::{Adapter, Result, StoragePlan, StorageRole, StorageServices, StoreBinding};

pub(crate) const PLAN: StoragePlan = StoragePlan {
    id: "primary",
    roles: &[
        (StorageRole::Runs, "primary"),
        (StorageRole::Conversations, "primary"),
        (StorageRole::Memory, "primary"),
        (StorageRole::Slack, "primary"),
    ],
    adapters: &[
        Adapter::Fixture,
        Adapter::Sqlite,
        Adapter::Postgres,
        Adapter::Supplied,
    ],
    require_durable: false,
    artifact_retention_seconds: 900,
    build,
};

/// Selection happens after launch preflight. A supplied handle is borrowed from the host.
fn build(binding: StoreBinding<'_>) -> Result<StorageServices> {
    match binding {
        StoreBinding::Supplied(services) => Ok(services.clone()),
        StoreBinding::Fixture | StoreBinding::Sqlite(_) | StoreBinding::Postgres { .. } => {
            binding.construct(storage().offline)
        }
    }
}

/// Require durable business rows and report receipts only for an enabled report.
pub(crate) const fn plan(reporting: bool) -> StoragePlan {
    if !reporting {
        return PLAN;
    }
    StoragePlan {
        roles: &[
            (StorageRole::Runs, "primary"),
            (StorageRole::Conversations, "primary"),
            (StorageRole::Memory, "primary"),
            (StorageRole::Slack, "primary"),
            (StorageRole::Tables, "primary"),
            (StorageRole::Artifacts, "primary"),
        ],
        require_durable: true,
        ..PLAN
    }
}
