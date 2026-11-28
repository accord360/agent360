//! The complete application registry and deployment configuration.
use crate::{agents, connections, constants::*, demo, tools, workflows};
use agent360_sdk::{
    AgentOptions, AgentPolicy, ApplicationDefinition, ChatSurface, ComponentCall, Effect, Error,
    IdentityPolicy, Input, LaunchConfig, Result, RuntimeSettings, SlackAgent, SlackFixture,
    StepOptions, StorageCapabilities, Transition, Trigger, TriggeredWorkflow, VerifiedCaller,
    WorkflowOptions,
    settings::{EnvField, SecretString},
};
use std::sync::Arc;

pub(crate) fn definition() -> Result<ApplicationDefinition> {
    let approval = EnvField::new(
        "AGENT360_EXAMPLE_REQUIRE_GTM_APPROVAL",
        "Require demo-owner approval before answering in the GTM workflow.",
        |value| value.parse().ok(),
    )
    .with_default("false");
    let setting = approval.clone();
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
    let mut app = ApplicationDefinition::new(APPLICATION_KEY, move |settings, config| {
        configure(config, settings.get(&setting).copied().unwrap_or_default())
    })
    .with_environment_prefix(ENVIRONMENT_PREFIX)
    .with_listen_address(([127, 0, 0, 1], 3600).into())
    .with_identity(identity)
    // The launcher selects memory/SQLite/PostgreSQL from declared environment settings.
    .with_storage_capabilities(StorageCapabilities {
        conversations: true,
        memory: true,
    })
    .with_demo(demo::run)
    .with_slack(vec![SlackAgent::new(GTM, SLACK)])
    .with_slack_fixture(SlackFixture {
        agent: GTM.into(),
        workspace: FIXTURE_WORKSPACE.into(),
        member: FIXTURE_MEMBER.into(),
        caller: owner,
        delivery: Arc::new(connections::slack::OfflineDelivery::default()),
    });
    app.api_flag("GTM workflow", APPROVAL_FLAG, approval)?;
    Ok(app)
}

fn configure(config: &mut LaunchConfig, require_approval: bool) -> Result<()> {
    config.runtime = RuntimeSettings {
        application: APPLICATION_KEY.into(),
        release: if require_approval {
            "gtm-agents-demo-approval-v1"
        } else {
            "gtm-agents-demo-v1"
        }
        .into(),
        ..RuntimeSettings::default()
    };

    // Tools and providers are shared by the registry and agent definitions.
    let qualification = tools::qualify_lead::register();
    let gtm_provider = Arc::new(agents::GtmFixture);
    let hr_provider = Arc::new(agents::HrFixture);
    config.tools = vec![qualification.clone()];
    config.providers = vec![
        (GTM_MODEL.into(), gtm_provider.clone()),
        ("hr-model".into(), hr_provider.clone()),
    ];
    config.agents = vec![
        agents::gtm::register(AgentOptions {
            instructions: "Use qualify_lead and report the internal next step.".into(),
            model: "fixture/gtm".into(),
            provider: gtm_provider,
            policy: message_policy(&[WEB, SLACK]),
            tools: vec![qualification.1],
            max_model_calls: 8,
        }),
        agents::hr::register(AgentOptions {
            instructions: "Answer HR questions.".into(),
            model: "fixture/hr".into(),
            provider: hr_provider,
            policy: message_policy(&[WEB]),
            tools: vec![],
            max_model_calls: 8,
        }),
    ];
    config.workflows = vec![
        workflows::gtm_flow::register(workflow_options(
            GTM,
            require_approval.then_some(DEMO_OWNER),
        ))?,
        workflows::hr_flow::register(workflow_options(HR, None))?,
    ];
    config.surfaces = vec![
        (WEB.into(), ChatSurface::Web),
        (SLACK.into(), ChatSurface::Slack),
    ];
    config.triggers = vec![
        (USER_MESSAGE.into(), Trigger::UserMessage),
        (GTM_WEBHOOK.into(), Trigger::Webhook),
    ];
    config.triggered_workflows = vec![
        TriggeredWorkflow {
            trigger: USER_MESSAGE.into(),
            target: Some(GTM.into()),
            workflow: GTM_FLOW.into(),
            translate: Ok,
        },
        TriggeredWorkflow {
            trigger: USER_MESSAGE.into(),
            target: Some(HR.into()),
            workflow: HR_FLOW.into(),
            translate: Ok,
        },
        TriggeredWorkflow {
            trigger: GTM_WEBHOOK.into(),
            target: None,
            workflow: GTM_FLOW.into(),
            translate: Ok,
        },
    ];
    Ok(())
}

fn message_policy(surfaces: &[&str]) -> AgentPolicy {
    AgentPolicy {
        surfaces: surfaces.iter().map(|value| (*value).into()).collect(),
        short_term_messages: 8,
        ..AgentPolicy::default()
    }
}

fn workflow_options(agent: &str, reviewer: Option<&str>) -> WorkflowOptions {
    WorkflowOptions {
        version: "2".into(),
        entry: StepOptions {
            version: "1".into(),
            input: Input::Root,
            next: Transition::Next(ANSWER_STEP.into()),
            effect: Effect::Pure,
            reviewer: None,
            references: vec![],
        },
        nodes: vec![workflows::steps::answer::register(StepOptions {
            version: "1".into(),
            input: Input::Previous,
            next: Transition::End,
            effect: Effect::Pure,
            reviewer: reviewer.map(str::to_owned),
            references: vec![ComponentCall::Agent { key: agent.into() }],
        })],
        // Retries are explicit runtime resume operations; no automatic retry is added.
        max_steps: 8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{ANSWER_STEP, DEMO_OWNER, GTM_FLOW, GTM_WEBHOOK, HR_FLOW};
    use agent360_sdk::MemoryRunStore;
    use agent360_sdk::StorageServices;
    use agent360_sdk::{Application, ApplicationConfig, Trigger};
    use agent360_sdk::{Invocation, RunStatus};
    use std::sync::Arc;

    fn configuration(store: Arc<MemoryRunStore>, require_approval: bool) -> Result<LaunchConfig> {
        let services = StorageServices::shared(store, false);
        let mut config = ApplicationConfig::new(services.run_store);
        config.conversation_store = services.conversation_store;
        config.memory_store = services.memory_store;
        configure(&mut config, require_approval)?;
        Ok(config)
    }
    use serde_json::json;

    #[test]
    fn graphs_keep_their_answer_step_and_review_policy() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let app = Application::from_config(configuration(store, true)?)?;
        let gtm = app.run_workflow(
            GTM_FLOW,
            "gtm-review",
            json!("Qualify Acme"),
            Invocation::default(),
        )?;
        assert_eq!(gtm.status, RunStatus::WaitingForApproval);
        assert_eq!(gtm.release, "gtm-agents-demo-approval-v1");
        assert_eq!(gtm.version, "2");
        let step_key = "main/1:answer";
        let step = &app.graph_run("gtm-review")?.steps[step_key];
        assert_eq!(step.node, ANSWER_STEP);
        assert_eq!(step.version, "1");
        assert_eq!(step.approval.as_ref().unwrap().reviewer, DEMO_OWNER);

        let hr = app.run_workflow(
            HR_FLOW,
            "hr-answer",
            json!("What is the leave policy?"),
            Invocation::default(),
        )?;
        assert_eq!(hr.status, RunStatus::Succeeded);
        assert_eq!(
            hr.output,
            Some(json!("Offline HR: What is the leave policy?"))
        );
        assert_eq!(hr.steps[step_key].node, ANSWER_STEP);
        assert_eq!(hr.steps[step_key].version, step.version);
        assert!(hr.steps[step_key].approval.is_none());
        Ok(())
    }

    #[test]
    fn validates_category_entries_at_assembly() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let mut config = configuration(Arc::clone(&store), false)?;
        config.triggers.push((GTM_WEBHOOK.into(), Trigger::Webhook));
        let Err(error) = Application::from_config(config) else {
            panic!("duplicate trigger was accepted");
        };
        assert!(error.to_string().contains("duplicate"));

        let mut config = configuration(store, false)?;
        config.workflows.clear();
        let Err(error) = Application::from_config(config) else {
            panic!("triggered workflow referencing a missing workflow was accepted");
        };
        assert!(error.to_string().contains("workflow"));
        Ok(())
    }
}
