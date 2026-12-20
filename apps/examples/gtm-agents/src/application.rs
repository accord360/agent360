//! The complete application registry and deployment configuration.
use crate::{agents, connections, constants::*, demo, tools, workflows};
use agent360_sdk::{
    AgentBuilder, AgentPolicy, ApplicationDefinition, ChatSurface, ComponentCall, Effect, Error,
    GenerationOptions, IdentityPolicy, Input, LaunchConfig, Model, ModelProvider, Result,
    RuntimeSettings, SlackAgent, SlackFixture, StepOptions, StorageCapabilities, Thinking,
    ThinkingLevel, Transition, Trigger, TriggeredWorkflow, VerifiedCaller, WorkflowOptions,
    settings::{EnvField, Requirement, SecretString},
};
use std::sync::Arc;

const DEFAULT_GEMINI_MODEL: &str = "gemini-3.1-flash-lite";
const GEMINI_PROFILE: &str = "gemini-model";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelMode {
    Fixture,
    Gemini,
}

enum Models {
    Fixture,
    Gemini {
        provider: Arc<dyn ModelProvider>,
        model: String,
    },
}

pub(crate) fn definition() -> Result<ApplicationDefinition> {
    let mode = EnvField::new(
        "AGENT360_EXAMPLE_MODEL_PROVIDER",
        "Choose fixture for offline runs or gemini for live GTM and HR models.",
        |value| match value {
            "fixture" => Some(ModelMode::Fixture),
            "gemini" => Some(ModelMode::Gemini),
            _ => None,
        },
    )
    .with_default("fixture");
    let model = EnvField::new(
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
    .with_default(DEFAULT_GEMINI_MODEL);
    let key = EnvField::secret(
        "GEMINI_API_KEY",
        "Gemini Developer API credential; never put this in model messages.",
        |value| !value.trim().is_empty() && !value.contains(['\r', '\n']),
    );
    let selected_mode = mode.clone();
    let selected_model = model.clone();
    let selected_key = key.clone();
    let timeout = EnvField::new(
        "AGENT360_EXAMPLE_RUN_TIMEOUT_MS",
        "Root run time limit in milliseconds; 0 disables the default deadline.",
        |value| value.parse::<u64>().ok().map(|ms| (ms > 0).then_some(ms)),
    )
    .with_default("120000");
    let selected_timeout = timeout.clone();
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
        let models = match settings.require(&selected_mode)? {
            ModelMode::Fixture => Models::Fixture,
            ModelMode::Gemini => Models::Gemini {
                provider: Arc::new(agent360_providers::GeminiProvider::new(
                    agent360_providers::ApiKey::new(settings.require(&selected_key)?.expose())?,
                )?),
                model: settings.require(&selected_model)?.clone(),
            },
        };
        configure(
            config,
            settings.get(&setting).copied().unwrap_or_default(),
            models,
        )?;
        config.runtime.run_timeout_ms = *settings.require(&selected_timeout)?;
        Ok(())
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
    app.settings()
        .selector("Model provider", &mode, Requirement::Optional)?;
    app.settings()
        .declare("Run control", &timeout, Requirement::Optional)?;
    let when_gemini = || Requirement::When {
        active: vec![GEMINI_PROFILE.into()],
        required: vec![GEMINI_PROFILE.into()],
        condition: "Required when AGENT360_EXAMPLE_MODEL_PROVIDER=gemini.".into(),
    };
    app.settings()
        .declare("Model provider", &model, when_gemini())?;
    app.settings()
        .declare("Model provider", &key, when_gemini())?;
    app.select_profile(move |settings, profile| {
        if settings.get(&mode) == Some(&ModelMode::Gemini) {
            profile.enable(GEMINI_PROFILE);
        }
    });
    app.api_flag("GTM workflow", APPROVAL_FLAG, approval)?;
    Ok(app)
}

fn configure(config: &mut LaunchConfig, require_approval: bool, models: Models) -> Result<()> {
    let live = matches!(models, Models::Gemini { .. });
    config.runtime = RuntimeSettings {
        application: APPLICATION_KEY.into(),
        release: match (live, require_approval) {
            (true, true) => "gtm-agents-gemini-approval-v1",
            (true, false) => "gtm-agents-gemini-v1",
            (false, true) => "gtm-agents-demo-approval-v1",
            (false, false) => "gtm-agents-demo-v1",
        }
        .into(),
        ..RuntimeSettings::default()
    };

    // Tools and providers are shared by the registry and agent definitions.
    let qualification = tools::qualify_lead::register();
    let (gtm_provider, hr_provider, gtm_model, hr_model, model_options): (
        Arc<dyn ModelProvider>,
        Arc<dyn ModelProvider>,
        String,
        String,
        GenerationOptions,
    ) = match models {
        Models::Fixture => (
            Arc::new(agents::GtmFixture),
            Arc::new(agents::HrFixture),
            "fixture/gtm".into(),
            "fixture/hr".into(),
            GenerationOptions::default(),
        ),
        Models::Gemini { provider, model } => {
            // Minimal thinking is supported by our default Flash-Lite profile.
            // Model overrides retain their native inference defaults.
            let thinking =
                (model == DEFAULT_GEMINI_MODEL).then_some(Thinking::Level(ThinkingLevel::Minimal));
            (
                provider.clone(),
                provider,
                model.clone(),
                model,
                GenerationOptions {
                    max_output_tokens: Some(1024),
                    thinking,
                    ..Default::default()
                },
            )
        }
    };
    let gtm_provider: Arc<dyn ModelProvider> = Arc::new(agents::GroundedGtmProvider(gtm_provider));
    config.tools = vec![qualification.clone()];
    config.providers = vec![
        (GTM_MODEL.into(), gtm_provider.clone()),
        ("hr-model".into(), hr_provider.clone()),
    ];
    let calls = if live { 4 } else { 8 };
    let gtm = AgentBuilder::new(GTM)
        .instructions(agents::GTM_INSTRUCTIONS)
        .model(Model::shared(gtm_provider, gtm_model).options(model_options.clone()))
        .policy(message_policy(&[WEB, SLACK]))
        .short_term_memory(8)
        .max_model_calls(calls)
        .tool(qualification)
        .build()?;
    let hr = AgentBuilder::new(HR)
        .instructions("Answer HR questions.")
        .model(Model::shared(hr_provider, hr_model).options(model_options))
        .policy(message_policy(&[WEB]))
        .short_term_memory(8)
        .max_model_calls(calls)
        .build()?;
    config.agents = vec![
        agents::gtm::register(gtm.into_options()),
        agents::hr::register(hr.into_options()),
    ];
    config.agents[0].agent_mut().name = "GTM Bot".into();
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
    crate::notifications::register(config)?;
    Ok(())
}

fn message_policy(surfaces: &[&str]) -> AgentPolicy {
    AgentPolicy {
        surfaces: surfaces.iter().map(|value| (*value).into()).collect(),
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
        configure(&mut config, require_approval, Models::Fixture)?;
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
            json!("Qualify Acme: 30 seats and USD 1200 monthly budget."),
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
    fn chat_intake_asks_only_missing_details_and_preserves_scoped_user_facts() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let app = Application::from_config(configuration(store, false)?)?;
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        let send = |id: &str, thread: &str, text: &str| {
            app.dispatch(
                agent360_sdk::IncomingEvent {
                    trigger: USER_MESSAGE.into(),
                    event_id: id.into(),
                    target: Some(GTM.into()),
                    surface: Some(WEB.into()),
                    thread: Some(thread.into()),
                    conversation: None,
                    payload: json!(text),
                },
                &caller,
                None,
            )
        };
        let answer = |result: &agent360_sdk::DispatchResult| {
            result
                .messages
                .iter()
                .find(|m| m.author == GTM)
                .unwrap()
                .content
                .as_str()
                .unwrap()
                .to_owned()
        };
        let first = send("intake-1", "intake", "Qualify Acme")?;
        assert!(answer(&first).contains("seat count"));
        assert!(answer(&first).contains("monthly budget"));
        let partial = send("intake-2", "intake", "50 seats")?;
        assert!(!answer(&partial).contains("seat count"));
        assert!(answer(&partial).contains("monthly budget"));
        let complete = send("intake-3", "intake", "USD 5,000 monthly budget")?;
        assert!(answer(&complete).contains("1250"));
        assert!(answer(&complete).contains("Acme"));
        let separate = send("intake-4", "another-thread", "Qualify Acme")?;
        assert!(answer(&separate).contains("seat count"));
        let new_company = send("intake-5", "intake", "Qualify Beta")?;
        assert!(answer(&new_company).contains("seat count"));
        assert!(answer(&new_company).contains("monthly budget"));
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

#[cfg(test)]
mod gemini_tests {
    use super::*;
    use agent360_sdk::{ApplicationConfig, MemoryRunStore};

    #[test]
    fn both_live_agents_use_gemini_flash_lite_with_bounded_low_cost_options() -> Result<()> {
        let provider: Arc<dyn ModelProvider> = Arc::new(agent360_providers::GeminiProvider::new(
            agent360_providers::ApiKey::new("offline-fixture-key")?,
        )?);
        let mut config: LaunchConfig = ApplicationConfig::new(Arc::new(MemoryRunStore::default()));
        configure(
            &mut config,
            false,
            Models::Gemini {
                provider,
                model: DEFAULT_GEMINI_MODEL.into(),
            },
        )?;
        assert!(
            config
                .providers
                .iter()
                .all(|(_, p)| p.descriptor().id == "gemini")
        );
        for registration in &config.agents {
            let agent = registration.agent();
            assert_eq!(agent.model, "gemini-3.1-flash-lite");
            assert_eq!(agent.max_model_calls, 4);
            assert_eq!(agent.model_options.max_output_tokens, Some(1024));
            assert_eq!(
                agent.model_options.thinking,
                Some(Thinking::Level(ThinkingLevel::Minimal))
            );
            assert!(agent.model_options.reasoning_effort.is_none());
        }
        Ok(())
    }

    #[test]
    fn model_override_does_not_force_an_incompatible_thinking_level() -> Result<()> {
        let provider: Arc<dyn ModelProvider> = Arc::new(agent360_providers::GeminiProvider::new(
            agent360_providers::ApiKey::new("offline-fixture-key")?,
        )?);
        let mut config: LaunchConfig = ApplicationConfig::new(Arc::new(MemoryRunStore::default()));
        configure(
            &mut config,
            false,
            Models::Gemini {
                provider,
                model: "gemini-3.1-pro-preview".into(),
            },
        )?;
        assert!(
            config
                .agents
                .iter()
                .all(|a| a.agent().model == "gemini-3.1-pro-preview"
                    && a.agent().model_options.thinking.is_none())
        );
        Ok(())
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;
    use agent360_sdk::Executor;
    use agent360_sdk::{
        AgentPhase, AgentProgress, Application, ApplicationConfig, Invocation, MemoryRunStore,
        ProgressSink, StorageServices,
    };
    use std::sync::Mutex;
    #[derive(Default)]
    struct Capture(Mutex<Vec<AgentPhase>>);
    impl ProgressSink for Capture {
        fn emit(&self, event: AgentProgress) {
            self.0.lock().unwrap().push(event.phase);
        }
    }
    #[test]
    fn annotated_main_agent_forwards_status_through_context_complete() -> Result<()> {
        let services = StorageServices::shared(Arc::new(MemoryRunStore::default()), false);
        let mut config: LaunchConfig = ApplicationConfig::new(services.run_store);
        configure(&mut config, false, Models::Fixture)?;
        let app = Application::from_config(config)?;
        let capture = Arc::new(Capture::default());
        let context = Invocation {
            progress: Some(capture.clone()),
            ..Default::default()
        };
        let report = app.get(GTM)?.execute_report(
            "Qualify Acme: 30 seats and USD 1200 monthly budget.",
            &context,
        );
        assert!(report.result?.contains("750"));
        let phases = capture.0.lock().unwrap();
        assert_eq!(phases.first(), Some(&AgentPhase::Started));
        assert!(phases.contains(&AgentPhase::ToolStarted));
        assert!(phases.contains(&AgentPhase::ToolSucceeded));
        assert!(phases.contains(&AgentPhase::PreparingResponse));
        assert_eq!(phases.last(), Some(&AgentPhase::Completed));
        Ok(())
    }
}
