//! Offline construction for source inspection and isolated tests.
use crate::agent360_src::{project::inventory, workflows};
use agent360_sdk::Project;
use agent360_sdk::{ModelBinding, Result};
pub(crate) fn project(models: &ModelBinding, approval: bool) -> Result<Project> {
    declare(models, approval, ENABLE_QUALIFICATION_REPORT)
}

use crate::agent360_src::project::ENABLE_QUALIFICATION_REPORT;

pub(crate) fn declare(models: &ModelBinding, approval: bool, reporting: bool) -> Result<Project> {
    declare_bound(models, approval, reporting, None)
}

pub(crate) fn declare_bound(
    models: &ModelBinding,
    approval: bool,
    reporting: bool,
    resources: Option<workflows::lead_qualification_report::Resources>,
) -> Result<Project> {
    if !reporting && resources.is_some() {
        return Err(agent360_sdk::Error("report is not enabled".into()));
    }
    let project = inventory()?.bind_deployment(models)?;
    let project = project.require_review(approval);
    if reporting {
        project
            .with_workflow_input(workflows::lead_qualification_report::ID, resources)?
            .build()
    } else {
        project.build()
    }
}
