//! Portable composition for GTM Agents. Only this declaration selects active components.
// Supporting modules are compiled only when imported. They select no components.
#[cfg(test)]
#[path = "../../tests/support/qualification_demo.rs"]
pub(crate) mod qualification_demo;
#[cfg(test)]
use super::model_profiles::defaults::DEFAULT_GEMINI_MODEL;
use super::model_profiles::gemini;
use super::{
    agents::{gtm::gtm, hr::hr},
    channels::{slack::slack, web::web},
    model_profiles::{flash::flash, flash_lite::flash_lite},
    notifications::slack::slack_notifications,
    observability::gtm_signals::gtm_signals,
    steps::internal_draft::internal_draft,
    storage::primary::primary_storage,
    tables::{lead_qualifications::lead_qualifications, leads::leads},
    triggers::{
        daily_capacity::daily_capacity, discount_request::discount_request,
        gtm_webhook::gtm_webhook, lead_import::lead_import, notification_test::notification_test,
    },
    workflows::{
        batch_follow_up::batch_follow_up, capacity_plan::capacity_plan,
        demo_follow_up::demo_follow_up, discount_review::discount_review, gtm_flow::gtm_flow,
        hr_flow::hr_flow, lead_audit::lead_audit, lead_intake::lead_intake,
        lead_qualification_report::lead_qualification_report,
    },
    workspaces::{draft_files, lead_reports},
};
#[allow(unused_imports)]
use super::{
    channels::replies as _,
    fixtures::inputs as _,
    fixtures::offline as _,
    integrations::drafts as _,
    memory::{gtm_memory as _, hr_memory as _},
    model_profiles::defaults as _,
    processors::lead_qualification as _,
    processors::verified_follow_up as _,
    settings::agents as _,
    tools::{plan_agent360_pilot as _, qualify_lead as _},
};
#[allow(unused_imports)]
use super::{
    integrations::{demo, inspection, report, slack as slack_fixture},
    settings::constants as _,
};
use crate::agent360_src::settings::constants::*;
use crate::agent360_src::workflows;
use agent360_sdk::builtins;

use agent360_sdk::{
    ApplicationDefinition, Error, IdentityPolicy, LaunchConfig, ModelBinding, Result, SlackAgent,
    SlackFixture, VerifiedCaller,
    settings::{EnvField, SecretString},
};
#[cfg(test)]
use agent360_sdk::{ModelProvider, Thinking, ThinkingLevel};
pub(crate) const ENABLE_QUALIFICATION_REPORT: bool = false;
#[cfg(test)]
use inspection::project as inspect_project;

use std::sync::Arc;

struct AgentCredentials;
impl agent360_sdk::AgentIdentity for AgentCredentials {
    fn get_token(&self, agent: &str, subject: Option<&SecretString>) -> Result<SecretString> {
        if subject.is_some() {
            return Err(Error(
                "Static agent credentials cannot delegate a user token".into(),
            ));
        }
        let key = match agent {
            GTM => "AGENT360_EXAMPLE_GTM_AGENT_TOKEN",
            HR => "AGENT360_EXAMPLE_HR_AGENT_TOKEN",
            _ => return Err(Error("No credential for this agent".into())),
        };
        std::env::var(key)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(SecretString::new)
            .ok_or_else(|| Error(format!("Missing {key}")))
    }
}
fn caller_policy() -> Result<IdentityPolicy> {
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    Ok(IdentityPolicy::new()
        .with_local_caller(owner.clone())
        .with_demo_bearer(owner.clone(), SecretString::new(DEFAULT_TOKEN))
        .with_demo_studio_inference()
        // This local demo trusts its operator to verify the external member ID.
        .with_slack_link_policy(move |agent, _member| {
            if agent != GTM {
                return Err(Error(
                    "only the GTM Slack app supports member linking".into(),
                ));
            }
            Ok(owner.clone())
        }))
}

fn definition() -> Result<ApplicationDefinition> {
    let mut inputs = agent360_sdk::launch::Inputs::default();
    let models = gemini::register(&mut inputs);
    let timeout = inputs.run_timeout("AGENT360_EXAMPLE_RUN_TIMEOUT_MS");
    let source = inputs.local_source(
        agent360_sdk::build_inputs!(),
        APPLICATION_KEY,
        "accord360/agent360",
        "apps/examples/gtm-agents",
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
    let report = report::register(&mut inputs);
    let app = inputs
        .application(
            inventory()?,
            ENABLE_QUALIFICATION_REPORT,
            timeout,
            source,
            move |inventory, settings, config, services, workspace| {
                let models = models(settings)?;
                let resources = report(settings, services, workspace)?;
                configure_runtime(
                    inventory,
                    config,
                    resources,
                    settings.get(&approval).copied().unwrap_or_default(),
                    models,
                )
            },
        )?
        .with_environment_prefix(ENVIRONMENT_PREFIX)
        .with_demo(demo::run)
        .with_slack(vec![SlackAgent::new(GTM, SLACK)])
        .with_slack_fixture(SlackFixture {
            agent: GTM.into(),
            workspace: FIXTURE_WORKSPACE.into(),
            member: FIXTURE_MEMBER.into(),
            caller: VerifiedCaller::new(DEMO_OWNER)?,
            delivery: Arc::new(slack_fixture::OfflineDelivery::default()),
        });
    Ok(app)
}

#[cfg(test)]
pub(crate) fn compiled_hashes() -> Result<std::collections::BTreeMap<String, String>> {
    agent360_sdk::build_inputs!().hashes()
}

#[cfg(test)]
fn configure(
    config: &mut LaunchConfig,
    require_approval: bool,
    models: ModelBinding,
) -> Result<()> {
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
    let base = match (live, require_approval) {
        (true, true) => "gtm-agents-gemini-approval",
        (true, false) => "gtm-agents-gemini",
        (false, true) => "gtm-agents-demo-approval",
        (false, false) => "gtm-agents-demo",
    };
    agent360_sdk::build_inputs!().install(
        builder,
        config,
        reporting.then_some(workflows::lead_qualification_report::ID),
        format!("{base}-v5"),
        |staged| {
            staged
                .runtime
                .test_scenarios
                .insert(GTM.into(), super::fixtures::inputs::qualification());
            staged.runtime.studio_tests = super::fixtures::inputs::examples();
            // Direct v5 calls return generated text without a channel reply.
            for flow in [GTM_FLOW, HR_FLOW] {
                let (_, chat) = staged
                    .workflows
                    .iter()
                    .find(|(id, _)| id == flow)
                    .ok_or_else(|| Error(format!("Missing configured chat workflow {flow}")))?;
                staged
                    .generation_only
                    .push(agent360_sdk::project::generation_only(chat)?);
            }
            Ok(())
        },
    )
}

pub(crate) fn project() -> agent360_sdk::launch::ProjectSettings {
    use agent360_sdk::{bootstrap::DeveloperStudio, launch::ProjectSettings};
    use std::path::Path;
    ProjectSettings::new(
        APPLICATION_KEY,
        || inspection::project(&ModelBinding::Fixture, false),
        definition,
    )
        .studio(DeveloperStudio {
            private_flag: "AGENT360_GTM_PRIVATE_STUDIO",
            state: Path::new("/studio-state"),
            socket: Path::new("/studio-ipc/admin.sock"),
            local_env: Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.env")),
            studio_link: "http://127.0.0.1:3000",
            retrieval_hint: "retrieve token locally with docker compose --profile gtm-agents exec -T example-gtm-agents-harness cat /studio-state/token",
        })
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

pub(crate) fn inventory() -> Result<agent360_sdk::ProjectBuilder> {
    use agent360_sdk::{
        Identity, Sandbox, WorkspaceRuntime,
        mounted::{Files, MemoryFilesystem, Provider, ReportLimits, SandboxSpec},
        workspace::Workspace,
    };
    use draft_files::{
        COUNT, DRAFT, DRAFT_CHECKS, DRAFT_FILES, DRAFT_LIMIT, DRAFT_MOUNT, bind_counter,
    };
    Ok(agent360_sdk::project! { APPLICATION_KEY;
        // Identity
        identity(Identity {
            callers: Some(caller_policy),
            agents: Some(Arc::new(AgentCredentials)),
        });

        // Observability
        observability(gtm_signals);

        // Storage
        storage(primary_storage);

        // Custom Workspaces
        workspace(Workspace {
            id: DRAFT_FILES,
            filesystem: MemoryFilesystem::per_run().limit_bytes(DRAFT_LIMIT),
            mounts: vec![DRAFT_MOUNT.into()],
            sandbox: Some((DRAFT_CHECKS, Sandbox::builder(
                SandboxSpec::new(Provider::Local, "local").command(COUNT)
            ).stage_input(DRAFT, "draft.txt").max_output_bytes(128))),
            runtime: Some(WorkspaceRuntime::new(APPLICATION_KEY, "drafts").sandbox_on_demand(bind_counter)),
            tools: vec![Files::Read, Files::ProposeWrite],
            max_files: 1,
            max_bytes: 4 * DRAFT_LIMIT,
            max_requests: 8,
            ..Default::default()
        }) @ workspaces::draft_files;

        workspace(Workspace {
            id: lead_reports::ID,
            filesystem: MemoryFilesystem::per_run().read_only()
                .limit_bytes(lead_reports::INPUT_BYTES + lead_reports::OUTPUT_BYTES),
            mounts: vec!["/".into()],
            sandbox: Some((lead_reports::RENDERER, lead_reports::renderer())),
            tools: vec![Files::Read],
            max_files: 2,
            report: Some(ReportLimits { input: lead_reports::INPUT_BYTES, output: lead_reports::OUTPUT_BYTES }),
            ..Default::default()
        }) @ workspaces::lead_reports;

        // Source owners for custom startup components.
        support("drafts") @ integrations::drafts;
        support("identities") @ settings::constants;
        support("gemini") @ model_profiles::gemini;
        support("report") @ integrations::report;
        support("demo") @ integrations::demo;
        support("inspection") @ integrations::inspection;
        support("slack") @ integrations::slack;

        // Project components.
        model_profile(flash_lite);
        model_profile(flash);

        // Agents
        agent(gtm);
        agent(hr);

        // Steps
        // Builtin Steps
        step(builtins::START);
        step(builtins::END);
        step(builtins::CONDITIONAL);
        step(builtins::PARALLEL);
        step(builtins::COLLECT);
        step(builtins::FOR_EACH);
        step(builtins::ITERATE);
        step(builtins::CALL_AGENT);
        step(builtins::REPLY);
        step(builtins::NOTIFY_GROUP);
        // Custom Steps
        step(internal_draft);

        // Workflows
        // Custom Workflows
        workflow(gtm_flow);
        workflow(hr_flow);
        workflow(lead_intake);
        workflow(lead_qualification_report);
        workflow(demo_follow_up);
        workflow(batch_follow_up);
        workflow(capacity_plan);
        workflow(lead_audit);
        workflow(discount_review);

        // Triggers
        // Custom Triggers
        trigger(daily_capacity);
        trigger(gtm_webhook);
        trigger(lead_import);
        trigger(discount_request);
        trigger(notification_test);

        // Channels
        channel(web);
        channel(slack);

        notification(slack_notifications);

        // Custom Triggered Workflows
        triggered_workflow(daily_capacity => capacity_plan);
        triggered_workflow(gtm_webhook => gtm_flow);
        triggered_workflow(lead_import => lead_audit);
        triggered_workflow(discount_request => discount_review);

        // Data Tables
        data_table(leads);
        data_table(lead_qualifications);
    })
}
