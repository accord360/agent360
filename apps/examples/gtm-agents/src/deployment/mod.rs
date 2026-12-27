//! Bind the portable project to deployment adapters and retain older release plans.
pub(crate) mod constants;
mod demo;
mod inspection;
pub(crate) mod recovery;
mod releases;
mod slack;
use crate::agent360_src::{
    model_profiles::defaults::{DEFAULT_GEMINI_MODEL, GEMINI_PROFILE},
    project::inventory,
    workflows,
};
use crate::deployment::constants::*;
use agent360_sdk::{
    ModelBinding, ApplicationDefinition, Error, IdentityPolicy, LaunchConfig, Result, SlackAgent, SlackFixture,
    VerifiedCaller,
    settings::{EnvField, Requirement, SecretString},
};
#[cfg(test)]
use agent360_sdk::{ModelProvider, Thinking, ThinkingLevel, Trigger, TriggeredWorkflow};
pub(crate) use inspection::{ENABLE_QUALIFICATION_REPORT, project};
#[cfg(test)]
pub(crate) use inspection::{declare, declare_bound};
#[cfg(test)]
use releases::{use_previous_release, use_retired_release};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelMode {
    Fixture,
    Gemini,
}

pub(crate) fn definition() -> Result<ApplicationDefinition> {
    let mut inputs = agent360_sdk::launch::Inputs::default();
    let when_gemini = || Requirement::When {
        active: vec![GEMINI_PROFILE.into()],
        required: vec![GEMINI_PROFILE.into()],
        condition: "Required when AGENT360_EXAMPLE_MODEL_PROVIDER=gemini.".into(),
    };
    let mode = inputs.selector(
        "Model provider",
        EnvField::new(
            "AGENT360_EXAMPLE_MODEL_PROVIDER",
            "Choose fixture for offline runs or gemini for live GTM and HR models.",
            |value| match value {
                "fixture" => Some(ModelMode::Fixture),
                "gemini" => Some(ModelMode::Gemini),
                _ => None,
            },
        )
        .with_default("fixture"),
        |mode, profile| {
            if *mode == ModelMode::Gemini {
                profile.enable(GEMINI_PROFILE)
            }
        },
    );
    let model = inputs.field(
        "Model provider",
        EnvField::new(
            "AGENT360_EXAMPLE_MODEL",
            "Gemini model ID; defaults to the low-cost stable Flash-Lite model.",
            |value| {
                (!value.is_empty()
                    && value
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')))
                .then(|| value.to_owned())
            },
        )
        .with_default(DEFAULT_GEMINI_MODEL),
        when_gemini(),
    );
    let key = inputs.field(
        "Model provider",
        EnvField::secret(
            "GEMINI_API_KEY",
            "Gemini Developer API credential; never put this in model messages.",
            |value| !value.trim().is_empty() && !value.contains(['\r', '\n']),
        ),
        when_gemini(),
    );
    let timeout = inputs.field(
        "Run control",
        EnvField::new(
            "AGENT360_EXAMPLE_RUN_TIMEOUT_MS",
            "Root run time limit in milliseconds; 0 disables the default deadline.",
            |value| value.parse::<u64>().ok().map(|ms| (ms > 0).then_some(ms)),
        )
        .with_default("120000"),
        Requirement::Optional,
    );
    let repository = inputs.field(
        "Project source",
        EnvField::new(
            "AGENT360_LOCAL_REPOSITORY",
            "Stable repository identity for linked GTM builds.",
            |value| {
                agent360_sdk::git::Build::validate_project(APPLICATION_KEY, value, ".", None)
                    .ok()
                    .map(|_| value.to_owned())
            },
        )
        .with_default("accord360/agent360"),
        Requirement::Optional,
    );
    let approval = inputs.flag(
        "GTM workflow",
        APPROVAL_FLAG,
        EnvField::new(
            "AGENT360_EXAMPLE_REQUIRE_GTM_APPROVAL",
            "Require demo-owner approval before answering in the GTM workflow.",
            |value| value.parse().ok(),
        )
        .with_default("false"),
    );
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    let trusted_owner = owner.clone();
    let identity = IdentityPolicy::new()
        .with_local_caller(owner.clone())
        .with_demo_bearer(owner.clone(), SecretString::new(DEFAULT_TOKEN))
        // This local demo trusts its operator to verify the external member ID.
        .with_slack_link_policy(move |agent, _member| {
            if agent != GTM {
                return Err(Error(
                    "only the GTM Slack app supports member linking".into(),
                ));
            }
            Ok(trusted_owner.clone())
        });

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
    let app = inventory()?
        .deployment(
            ENABLE_QUALIFICATION_REPORT,
            move |inventory, settings, config, services, workspace| {
                let models = match settings.require(&mode)? {
                    ModelMode::Fixture => ModelBinding::Fixture,
                    ModelMode::Gemini => ModelBinding::Provider {
                        provider: Arc::new(agent360_providers::GeminiProvider::new(
                            agent360_providers::ApiKey::new(settings.require(&key)?.expose())?,
                        )?),
                        model: settings.require(&model)?.clone(),
                    },
                };
                let resources = if ENABLE_QUALIFICATION_REPORT {
                    Some(workflows::lead_qualification_report::Resources::deployed(
                        services,
                        workspace,
                        settings.require(&image)?,
                        settings.get(&provision).copied().unwrap_or(false),
                    )?)
                } else {
                    None
                };
                configure_runtime(
                    inventory,
                    config,
                    resources,
                    settings.get(&approval).copied().unwrap_or_default(),
                    models,
                )?;
                config.runtime.run_timeout_ms = *settings.require(&timeout)?;
                config.runtime.local_source = Some(agent360_sdk::LocalSource {
                    repository: settings.require(&repository)?.clone(),
                    root: "apps/examples/gtm-agents".into(),
                    evidence: agent360_sdk::build_inputs!().evidence(),
                });
                Ok(())
            },
        )?
        .with_environment_prefix(ENVIRONMENT_PREFIX)
        .with_listen_address(([127, 0, 0, 1], 3600).into())
        .with_identity(identity)
        .with_demo(demo::run)
        .with_slack(vec![SlackAgent::new(GTM, SLACK)])
        .with_slack_fixture(SlackFixture {
            agent: GTM.into(),
            workspace: FIXTURE_WORKSPACE.into(),
            member: FIXTURE_MEMBER.into(),
            caller: owner,
            delivery: Arc::new(slack::OfflineDelivery::default()),
        });
    inputs.bind(app)
}

pub(crate) fn compiled_hashes() -> Result<std::collections::BTreeMap<String, String>> {
    agent360_sdk::build_inputs!().hashes()
}

#[cfg(test)]
fn configure(config: &mut LaunchConfig, require_approval: bool, models: ModelBinding) -> Result<()> {
    configure_runtime(inventory()?, config, None, require_approval, models)
}
fn configure_runtime(
    inventory: agent360_sdk::ProjectBuilder,
    config: &mut LaunchConfig,
    resources: Option<workflows::lead_qualification_report::Resources>,
    require_approval: bool,
    models: ModelBinding,
) -> Result<()> {
    let live = matches!(models, ModelBinding::Provider { .. });
    let reporting = resources.is_some();
    let mut builder = inventory
        .bind_deployment(&models)?
        .require_review(require_approval);
    if reporting {
        builder =
            builder.with_workflow_input(workflows::lead_qualification_report::ID, resources)?;
    }
    let project = builder.build_verified(&compiled_hashes()?)?;
    let sources = project.source_index()?;
    let mut staged = project.bind_launch_storage(config)?;
    staged.runtime.test_scenarios.insert(
        crate::deployment::constants::GTM.into(),
        crate::agent360_src::fixtures::inputs::qualification(),
    );
    staged.runtime.studio_tests = crate::agent360_src::fixtures::inputs::examples();
    if reporting {
        staged.runtime.ready_tables.extend(
            sources
                .references
                .get(&format!(
                    "workflow/{}",
                    workflows::lead_qualification_report::ID
                ))
                .into_iter()
                .flatten()
                .filter(|id| id.starts_with("table/"))
                .cloned(),
        );
    }
    staged.runtime.project_sources = Some(sources);
    let base = match (live, require_approval) {
        (true, true) => "gtm-agents-gemini-approval",
        (true, false) => "gtm-agents-gemini",
        (false, true) => "gtm-agents-demo-approval",
        (false, false) => "gtm-agents-demo",
    };
    staged.runtime.release = format!("{base}-v5");
    releases::restore(&mut staged, base, require_approval)?;
    *config = staged;
    Ok(())
}

pub(crate) fn deployment() -> agent360_sdk::launch::Deployment {
    use agent360_sdk::{bootstrap::DeveloperStudio, launch::Deployment};
    use std::path::Path;
    Deployment {
        key: APPLICATION_KEY,
        inspect: || project(&ModelBinding::Fixture, false),
        configure: definition,
        studio: DeveloperStudio {
            private_flag: "AGENT360_GTM_PRIVATE_STUDIO",
            state: Path::new("/studio-state"),
            socket: Path::new("/studio-ipc/admin.sock"),
            local_env: Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.env")),
            studio_link: "http://127.0.0.1:3000",
            retrieval_hint: "retrieve token locally with docker compose --profile gtm-agents exec -T example-gtm-agents-harness cat /studio-state/token",
        },
    }
}
#[cfg(test)]
#[path = "../../tests/support/application.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/support/gemini.rs"]
mod gemini_tests;

#[cfg(test)]
#[path = "../../tests/support/progress.rs"]
mod progress_tests;

#[cfg(test)]
#[path = "../../tests/support/compatibility.rs"]
mod compatibility;
