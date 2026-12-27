//! Activation requirements for the optional report.
use crate::agent360_src::{
    project::ENABLE_QUALIFICATION_REPORT, workflows::lead_qualification_report::Resources,
};
use agent360_sdk::{
    Result, StorageServices, Workspace,
    launch::Inputs,
    settings::{EnvField, Requirement, ResolvedSettings},
};

pub(crate) fn register(
    inputs: &mut Inputs,
) -> impl FnOnce(&ResolvedSettings, &StorageServices, &Workspace) -> Result<Option<Resources>> + use<>
{
    let image = inputs.when(
        ENABLE_QUALIFICATION_REPORT,
        "Report sandbox",
        EnvField::new(
            "AGENT360_EXAMPLE_REPORT_IMAGE",
            "Pinned local Python renderer image digest.",
            |s| {
                s.strip_prefix("sha256:")
                    .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(|_| s.to_owned())
            },
        ),
        Requirement::Required,
    );
    let provision = inputs.when(
        ENABLE_QUALIFICATION_REPORT,
        "Report tables",
        EnvField::new(
            "AGENT360_EXAMPLE_REPORT_PROVISION",
            "Authorize initial schema registration for the opted-in report.",
            |s| s.parse::<bool>().ok(),
        ),
        Requirement::Optional,
    );
    move |settings, services, workspace| {
        let resources = if ENABLE_QUALIFICATION_REPORT {
            Some(Resources::deployed(
                services,
                workspace,
                settings.require(&image)?,
                settings.get(&provision).copied().unwrap_or(false),
            )?)
        } else {
            None
        };
        Ok(resources)
    }
}
