//! Named project store. Durable connections are supplied only by the launcher.
use agent360_sdk::{MemoryRunStore, ProjectStorage, StorageCapabilities};
#[agent360_sdk::storage(name = "primary")]
pub(crate) fn primary_storage() -> agent360_sdk::ApplicationStorage {
    agent360_sdk::ApplicationStorage::new(storage(), PLAN).with_table_storage(plan(true))
}

const fn storage() -> ProjectStorage {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::{
        memory::{gtm_memory::gtm_memory as sales, hr_memory::hr_memory},
        tables::{lead_qualifications::lead_qualifications, leads::leads},
        workspaces::lead_reports::{configured_renderer, lead_reports},
    };
    use agent360_sdk::{Project, project, project_source};
    #[test]
    fn named_components_preserve_typed_builder_and_owners() -> Result<()> {
        let named = project! {"comparison";
            data_table(lead_qualifications);
            memory(sales); memory(hr_memory); storage(primary_storage);
            workspace(lead_reports); data_table(leads);
        }
        .build()?;
        let explicit = Project::builder("comparison", project_source!("project.rs"))
            .registered_storage(storage(), PLAN, project_source!("storage/primary.rs"))
            .memory(
                sales().named("gtm-memory"),
                project_source!("memory/gtm_memory.rs"),
            )
            .memory(
                hr_memory().named("hr-memory"),
                project_source!("memory/hr_memory.rs"),
            )
            .table(leads().named("leads"), project_source!("tables/leads.rs"))
            .table(
                lead_qualifications().named("lead_qualifications"),
                project_source!("tables/lead_qualifications.rs"),
            )
            .mounted_workspace(
                "lead-reports",
                crate::agent360_src::workspaces::lead_reports::files()?,
                project_source!("workspaces/lead_reports.rs"),
            )
            .execution_sandbox(
                "report-builder",
                configured_renderer()?,
                project_source!("workspaces/lead_reports.rs"),
            )
            .build()?;
        assert_eq!(
            serde_json::json!(named.source_index()?),
            serde_json::json!(explicit.source_index()?)
        );
        assert!(
            named
                .host()?
                .application()
                .composition_inventory()?
                .uses
                .is_empty()
        );
        assert!(project! {"comparison";memory(sales);}.build().is_err());
        assert!(
            project! {"comparison";}
                .execution_sandbox(
                    "report-builder",
                    configured_renderer()?,
                    project_source!("workspaces/lead_reports.rs")
                )
                .build()
                .is_err()
        );
        assert!(
            project! {"comparison";data_table(lead_qualifications);}
                .build()
                .is_err()
        );
        assert!(
            project! {"comparison";data_table(leads);data_table(leads);}
                .build()
                .is_err()
        );
        Ok(())
    }
    #[test]
    fn invalid_storage_or_render_settings_fail_before_launch() -> Result<()> {
        let selected = primary_storage::definition()?;
        let mut bad = selected;
        bad.value.plan.id = "foreign";
        assert!(bad.select_storage(project! {"invalid";}).is_err());
        let mut bad = primary_storage::definition()?;
        bad.value.plan.roles = &[];
        assert!(bad.select_storage(project! {"invalid";})?.build().is_err());
        let mut bad = configured_renderer()?;
        bad.0.timeout_ms = 0;
        assert!(
            project! {"invalid";}
                .mounted_workspace(
                    "lead-reports",
                    crate::agent360_src::workspaces::lead_reports::files()?,
                    project_source!("workspaces/lead_reports.rs")
                )
                .execution_sandbox(
                    "report-builder",
                    bad,
                    project_source!("workspaces/lead_reports.rs")
                )
                .build()
                .is_err()
        );
        Ok(())
    }
}
