//! The complete application registry and deployment configuration.
use crate::{
    agent360_src::{agents, tools, workflows},
    connections,
    constants::*,
    demo,
};
use agent360_sdk::{
    ApplicationDefinition, Error, GenerationOptions, IdentityPolicy, LaunchConfig, Model,
    ModelProvider, Result, RuntimeSettings, SlackAgent, SlackFixture, StorageCapabilities,
    Thinking, ThinkingLevel, Trigger, TriggeredWorkflow, VerifiedCaller,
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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentDefaults {
    gtm: usize,
    hr: usize,
}
fn agent_defaults() -> Result<AgentDefaults> {
    let values: AgentDefaults = serde_json::from_str(include_str!("agent-defaults.json"))
        .map_err(|_| Error("invalid agent defaults".into()))?;
    if !(1..=8).contains(&values.gtm) || !(1..=8).contains(&values.hr) {
        return Err(Error("agent call limits must be within 1..=8".into()));
    }
    Ok(values)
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
        source_defaults: serde_json::from_str(include_str!("studio.json"))
            .map_err(|_| agent360_sdk::Error("invalid Studio source defaults".into()))?,
        studio_tests: [
            ("agent/gtm", serde_json::json!("What can you help with?")),
            ("agent/hr", serde_json::json!("How do I request leave?")),
            (
                "workflow/demo-follow-up",
                serde_json::json!("Prepare a product evaluation"),
            ),
            (
                "tool/qualify_lead",
                serde_json::json!({"company":"Demo","seats":12,"monthly_budget_usd":600}),
            ),
            (
                "model/gtm",
                serde_json::json!("Describe a sales demo in one sentence."),
            ),
            (
                "model/hr",
                serde_json::json!("Describe a leave request in one sentence."),
            ),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v))
        .collect(),
        studio_model_providers: [
            ("gtm".into(), GTM_MODEL.into()),
            ("hr".into(), "hr-model".into()),
        ]
        .into(),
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

    let previous = config.runtime.release.clone();
    let base = previous.trim_end_matches("-v1");
    let v2 = format!("{base}-v2");
    config.runtime.release = format!("{base}-v3");
    fn private_slack(agent: &str, surface: &str, thread: &str, _: &str) -> bool {
        agent == GTM
            && surface == SLACK
            && serde_json::from_str::<[String; 3]>(thread)
                .is_ok_and(|[_, channel, _]| channel.starts_with('D'))
    }
    config.private_reply_policy = Some(if live {
        private_slack
    } else {
        |agent, surface, thread, user| {
            private_slack(agent, surface, thread, user)
                || (agent == GTM
                    && surface == SLACK
                    && serde_json::from_str::<[String; 3]>(thread).is_ok_and(
                        |[team, channel, _]| team == FIXTURE_WORKSPACE && channel == "demo-channel",
                    ))
        }
    });
    // Tools and providers are shared by the registry and agent definitions.
    let qualification = tools::qualify_lead::tool();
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
    let defaults = agent_defaults()?;
    let calls: usize = if live { 4 } else { 8 };
    let gtm = agents::gtm::build(
        Model::shared(gtm_provider, gtm_model).options(model_options.clone()),
        calls.min(defaults.gtm),
        qualification.1,
    )?;
    let hr = agents::hr::build(
        Model::shared(hr_provider, hr_model).options(model_options),
        calls.min(defaults.hr),
    )?;
    workflows::pipeline::register(config, require_approval);
    config.recovery.push((
        previous.clone(),
        workflows::gtm::previous(&gtm, require_approval)?,
    ));
    config
        .recovery
        .push((previous.clone(), workflows::hr::previous(&hr)?));
    config
        .generation_only
        .push(workflows::gtm::generate(&gtm, require_approval)?);
    config.generation_only.push(workflows::hr::generate(&hr)?);
    let sales = workflows::gtm::build(&gtm, require_approval)?;
    let people = workflows::hr::build(&hr)?;
    gtm.on_message(config, sales)?;
    hr.on_message(config, people)?;
    if live {
        // Compatible Gemini text models supporting tools and minimal thinking.
        for registration in &mut config.agents {
            if matches!(registration.key(), GTM | HR) {
                registration.agent_mut().policy.studio_models.extend(
                    [
                        DEFAULT_GEMINI_MODEL,
                        "gemini-3.5-flash-lite",
                        "gemini-3.6-flash",
                    ]
                    .map(str::to_owned),
                );
            }
        }
    }
    config.triggers.push((GTM_WEBHOOK.into(), Trigger::Webhook));
    config.triggered_workflows.push(TriggeredWorkflow {
        trigger: GTM_WEBHOOK.into(),
        target: None,
        workflow: GTM_FLOW.into(),
        translate: Ok,
    });
    workflows::showcase::register(config);
    workflows::notifications::register(config, &previous, &v2)?;
    config.retired_generation.extend(
        config
            .generation_only
            .iter()
            .map(|graph| (v2.clone(), graph.clone())),
    );
    // Unchanged workflows may also have in-flight runs under the previous release.
    for (id, graph) in &config.workflows {
        config.recovery.push((v2.clone(), graph.clone()));
        if !config
            .recovery
            .iter()
            .any(|(release, old)| *release == previous && old.id == *id)
        {
            config.recovery.push((previous.clone(), graph.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
fn use_previous_release(config: &mut LaunchConfig) {
    use_retired_release(config, "v1");
}
#[cfg(test)]
fn use_retired_release(config: &mut LaunchConfig, version: &str) {
    let release = config.runtime.release.trim_end_matches("v3").to_owned() + version;
    config.runtime.release = release.clone();
    config.notification_webhooks.clear();
    config
        .triggers
        .push(("notification-test".into(), Trigger::Webhook));
    config.triggered_workflows.push(TriggeredWorkflow {
        trigger: "notification-test".into(),
        target: None,
        workflow: "notification-batch".into(),
        translate: Ok,
    });
    config.workflows = config
        .recovery
        .drain(..)
        .filter(|(r, _)| r == &release)
        .map(|(_, graph)| (graph.id.clone(), graph))
        .collect();
    config.retired_generation.clear();
    if version == "v1" {
        config.generation_only.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{DEMO_OWNER, GTM_FLOW, GTM_WEBHOOK, HR_FLOW};
    use agent360_sdk::MemoryRunStore;
    use agent360_sdk::StorageServices;
    use agent360_sdk::{Application, ApplicationConfig, Trigger};
    use agent360_sdk::{Invocation, RunStatus};
    #[test]
    fn showcase_runs_locally() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        let daily = app.tick(32400)?;
        assert_eq!(daily.len(), 1);
        assert_eq!(daily[0].run.output.as_ref().unwrap()["slots"], 18);
        let id = &daily[0].run.id;
        let (trace, record) = app.studio_trace(&VerifiedCaller::new("scheduler")?, id)?;
        assert!(trace.is_some());
        assert_eq!(record["workflow"], "capacity-plan");
        assert!(!record["events"].as_array().unwrap().is_empty());
        assert!(
            app.studio_trace(&VerifiedCaller::new("outsider")?, id)
                .is_err()
        );
        assert!(app.tick(32400)?.is_empty());
        for key in ["workflow/capacity-plan", "workflow/lead-audit"] {
            let output = app.studio_test(key, app.studio_test_input(key).unwrap().clone(), 0)?;
            if key.ends_with("audit") {
                assert_eq!(output["invalid"], 1);
                assert_eq!(output["rows"][1]["index"], 1);
            }
        }
        let run = |flow, id, value| app.run_workflow(flow, id, value, Invocation::default());
        assert_eq!(
            run("lead-audit", "empty", json!([]))?.status,
            RunStatus::Failed
        );
        assert_eq!(
            run("discount-review", "small", json!({"percent":10}))?
                .output
                .unwrap()["approved_by"],
            "policy"
        );
        assert_eq!(
            run("discount-review", "large", json!({"percent":15}))?.status,
            RunStatus::WaitingForApproval
        );
        app.decide(
            "large",
            "main/1:approve-discount",
            &VerifiedCaller::new(DEMO_OWNER)?,
            true,
        )?;
        assert_eq!(
            app.resume_workflow("large")?.output.unwrap()["approved_by"],
            "reviewer"
        );
        Ok(())
    }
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
    fn for_each_calls_real_follow_up_with_distinct_child_ids() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        let run = app.run_workflow(
            "batch-follow-up",
            "batch",
            json!(["first", "second", "first"]),
            Invocation::default(),
        )?;
        let output = run.output.unwrap();
        for (i, text) in ["first", "second", "first"].iter().enumerate() {
            assert_eq!(output[i]["index"], i);
            assert!(output[i]["output"].as_str().unwrap().contains(text));
            let child = app.graph_run(&format!("batch/main/0:reviews/item:{i}/0:plan-review"))?;
            assert_eq!(child.status, RunStatus::Succeeded);
        }
        Ok(())
    }
    #[test]
    fn studio_tests_use_authorized_registered_targets() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        for key in [
            "agent/hr",
            "model/hr",
            "tool/qualify_lead",
            "workflow/demo-follow-up",
        ] {
            let input = app.studio_test_input(key).unwrap().clone();
            let output = app.studio_test(key, input.clone(), 0)?;
            assert!(output.is_string() || output["estimated_monthly_usd"] == 300);
            assert!(app.studio_test(key, input, 1).is_err());
            assert!(app.studio_test(key, json!(null), 0).is_err());
        }
        for key in [
            "workflow/lead-intake",
            "workflow/notification-batch",
            "tool/missing",
            "model/unknown",
        ] {
            assert!(app.studio_test(key, json!("demo"), 0).is_err());
        }
        Ok(())
    }
    #[test]
    fn source_defaults_are_validated_and_apply_to_all_registrations() -> Result<()> {
        let build = |schema| {
            let mut c = configuration(Arc::new(MemoryRunStore::default()), false)?;
            c.runtime.source_defaults.insert(
                r#"step-schema/["shared","internal-draft","1"]"#.into(),
                json!({"input_schema":schema,"output_schema":null}),
            );
            c.runtime
                .source_defaults
                .insert(r#"binding/["gtm","web"]"#.into(), json!({"enabled":false}));
            Application::from_config(c)
        };
        assert!(build(json!({"type":"object"})).is_err());
        let app = build(json!({"type":"string","minLength":5}))?;
        let s = app.snapshot(None)?;
        assert_eq!(
            s.components[r#"binding/["gtm","web"]"#].config["enabled"],
            false
        );
        for flow in ["lead-intake", "demo-follow-up"] {
            assert!(
                app.check_step(&s, flow, "internal-draft", "input_schema", &json!("tiny"))
                    .is_err()
            );
        }
        Ok(())
    }
    #[test]
    fn lead_pipeline_routes_and_executes_nested_follow_up() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        for (id, budget, expected) in [
            ("lead-ready", 600, "Demo agenda"),
            ("lead-nurture", 100, "Review budget"),
        ] {
            let run = app.run_workflow(
                "lead-intake",
                id,
                json!({"company":"Acme","seats":12,"monthly_budget_usd":budget}),
                Invocation::default(),
            )?;
            assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
            let result = run.output.unwrap();
            let text = result.as_str().unwrap();
            assert!(
                text.starts_with("Internal draft")
                    && text.contains(expected)
                    && text.contains("Acme"),
                "{text}"
            );
            if budget == 600 {
                assert!(text.contains("Offline GTM qualification"));
            }
        }
        Ok(())
    }

    #[test]
    fn catalog_covers_registered_gtm_components_and_excludes_private_settings() -> Result<()> {
        let mut config = configuration(Arc::new(MemoryRunStore::default()), false)?;
        config.runtime.operators.insert("private-operator".into());
        config
            .runtime
            .studio_tests
            .insert("agent/gtm".into(), json!("private-fixture"));
        let mut keys = Vec::new();
        for registration in &config.agents {
            for kind in ["agent", "prompt", "memory", "model"] {
                keys.push(format!("{kind}/{}", registration.key()));
            }
            for surface in &registration.agent().policy.surfaces {
                keys.push(format!("binding/{}", json!([registration.key(), surface])));
            }
        }
        for (flow, graph) in &config.workflows {
            keys.push(format!("workflow/{flow}"));
            for node in graph.nodes.keys() {
                keys.push(format!("step/{}", json!([flow, node])));
            }
        }
        for route in &config.triggered_workflows {
            keys.push(format!("route/{}", json!([route.trigger, route.target])));
        }
        keys.extend(
            config
                .providers
                .iter()
                .map(|(id, _)| format!("provider/{id}")),
        );
        keys.extend(
            config
                .notification_sinks
                .iter()
                .flat_map(|(id, _)| [format!("notification/{id}"), format!("delivery/{id}")]),
        );
        let app = Application::from_config(config)?;
        keys.extend(app.tool_keys().map(|id| format!("tool/{id}")));
        keys.extend(app.surface_keys().map(|id| format!("surface/{id}")));
        keys.extend(app.trigger_keys().map(|id| format!("trigger/{id}")));
        let catalog = app.snapshot(None)?.components;
        assert_eq!(app.messaging_definitions().len(), 3);
        assert_eq!(
            catalog
                .keys()
                .filter(|k| k.starts_with("workflow/"))
                .count(),
            8
        );
        for name in [
            "notification-batch",
            "notification-delivery",
            "sdk.notify-group.notification-test",
            "sdk.delivery.slack-notifications",
        ] {
            assert!(app.workflow(name).is_err());
            assert!(!catalog.keys().any(|key| key.contains(name)));
            assert!(
                app.run_workflow(name, "forbidden", json!({}), Invocation::default())
                    .is_err()
            );
        }
        assert_eq!(
            catalog["trigger/notification-test"].config["builtin"],
            "sdk.notify-group"
        );
        for flow in [GTM_FLOW, HR_FLOW] {
            for node in ["generate-response", "reply"] {
                assert!(catalog.contains_key(&format!("step/{}", json!([flow, node]))));
            }
            assert!(!catalog.contains_key(&format!("step/{}", json!([flow, "answer"]))));
        }
        for key in keys {
            assert!(catalog.contains_key(&key), "{key}");
        }
        for (key, d) in &catalog {
            assert_eq!(key, &d.key());
            assert_eq!(d.schema["type"], "object");
            for edge in &d.references {
                assert!(catalog.contains_key(edge), "{key} -> {edge}");
            }
        }
        assert!(!json!(catalog).to_string().contains("private-"));
        Ok(())
    }

    #[test]
    fn studio_source_paths_resolve_for_registered_components() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        let catalog = app.snapshot(None)?.components;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let bindings: serde_json::Value =
            serde_json::from_str(include_str!("../studio.bindings.json")).unwrap();
        assert_eq!(bindings["project"], APPLICATION_KEY);
        let files = bindings["components"].as_object().unwrap();
        for (key, paths) in files {
            if key == "configuration/defaults" {
                assert_eq!(paths, &json!(["src/studio.json"]));
                continue;
            }
            assert!(catalog.contains_key(key), "unknown source binding {key}");
            let paths = paths.as_array().unwrap();
            assert!(!paths.is_empty());
            for path in paths {
                let path = path.as_str().unwrap();
                assert!(
                    path.starts_with("src/agent360_src/") && root.join(path).is_file(),
                    "{key} -> {path}"
                );
            }
        }
        for key in catalog.keys() {
            if matches!(
                key.split_once('/').map(|(kind, _)| kind),
                Some(
                    "agent" | "prompt" | "surface" | "tool" | "workflow" | "step" | "notification"
                )
            ) {
                assert!(files.contains_key(key), "missing source binding {key}");
            }
        }
        Ok(())
    }

    #[test]
    fn agent_owned_bindings_preserve_channel_boundaries() -> Result<()> {
        let config = configuration(Arc::new(MemoryRunStore::default()), false)?;
        assert_eq!(config.surfaces.len(), 2);
        let app = Application::from_config(config)?;
        assert!(app.has_chat_triggered_workflow(GTM, WEB, USER_MESSAGE));
        assert!(app.has_chat_triggered_workflow(GTM, SLACK, USER_MESSAGE));
        assert!(app.has_chat_triggered_workflow(HR, WEB, USER_MESSAGE));
        assert!(!app.has_chat_triggered_workflow(HR, SLACK, USER_MESSAGE));
        let denied = app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: "denied".into(),
                target: Some(HR.into()),
                surface: Some(SLACK.into()),
                thread: Some("thread".into()),
                conversation: None,
                payload: json!("What is the leave policy?"),
            },
            &VerifiedCaller::new(DEMO_OWNER)?,
            None,
        );
        assert_eq!(
            denied.err().unwrap().0,
            "agent has not enabled this surface"
        );
        Ok(())
    }

    #[test]
    fn legacy_gtm_hr_history_reopens_without_sdk_placements() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        for agent in [GTM, "hr"] {
            let event = agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: format!("old-{agent}"),
                target: Some(agent.into()),
                surface: Some(WEB.into()),
                thread: Some("thread".into()),
                conversation: None,
                payload: json!("Hello"),
            };
            let mut old = configuration(store.clone(), false)?;
            use_previous_release(&mut old);
            let first = Application::from_config(old)?.dispatch(event.clone(), &caller, None)?;
            let reopened = Application::from_config(configuration(store.clone(), false)?)?;
            let again = reopened.dispatch(event, &caller, None)?;
            assert_eq!(again.run.id, first.run.id);
            assert!(!again.run.context.explicit_reply);
            assert_eq!(again.messages.len(), first.messages.len());
            assert_eq!(again.run.output, first.run.output);
        }
        Ok(())
    }
    #[test]
    fn simultaneous_gtm_replies_stay_on_the_originating_thread() -> Result<()> {
        let app =
            Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        connections::slack::bind_fixture(&app, &caller)?;
        let send = |surface: &str, thread: &str, id: &str, company: &str| {
            app.dispatch(
                agent360_sdk::IncomingEvent {
                    trigger: USER_MESSAGE.into(),
                    event_id: id.into(),
                    target: Some(GTM.into()),
                    surface: Some(surface.into()),
                    thread: Some(if surface == SLACK {
                        json!([FIXTURE_WORKSPACE, "D1", thread]).to_string()
                    } else {
                        thread.into()
                    }),
                    conversation: None,
                    payload: json!(format!(
                        "Qualify {company}: 30 seats and USD 1200 monthly budget."
                    )),
                },
                &caller,
                None,
            )
        };
        let (web, slack) = std::thread::scope(|scope| {
            let web = scope.spawn(|| send(WEB, "shared", "web-1", "Acme"));
            let slack = send(SLACK, "shared", "slack-1", "Globex");
            (web.join().unwrap(), slack)
        });
        let (web, slack) = (web?, slack?);
        assert_ne!(web.conversation, slack.conversation);
        for (turn, own, other) in [(&web, "Acme", "Globex"), (&slack, "Globex", "Acme")] {
            let history = app.conversation(&caller, turn.conversation.as_deref().unwrap())?;
            let replies: Vec<_> = history
                .messages
                .iter()
                .filter(|m| m.author == GTM)
                .collect();
            assert_eq!(replies.len(), 1);
            let reply = replies[0].content["text"].as_str().unwrap();
            assert!(reply.contains(own) && !reply.contains(other), "{reply}");
        }
        assert_eq!(
            send(SLACK, "shared", "slack-2", "Globex")?.conversation,
            slack.conversation
        );
        assert_ne!(
            send(SLACK, "another", "slack-3", "Globex")?.conversation,
            slack.conversation
        );
        Ok(())
    }

    #[test]
    fn keyed_webhook_resumes_on_original_release() -> Result<()> {
        use agent360_sdk::{DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink};
        use std::sync::Mutex;
        #[derive(Default)]
        struct Sink(Mutex<Vec<DeliveryRequest>>, std::sync::atomic::AtomicBool);
        impl DeliverySink for Sink {
            fn send(&self, r: &DeliveryRequest, _: &Invocation) -> Result<DeliveryOutcome> {
                if r.content["external_user"] == "bob"
                    && !self.1.swap(true, std::sync::atomic::Ordering::SeqCst)
                {
                    return Ok(DeliveryOutcome::Retryable {
                        message: "fixture rate limit".into(),
                        retry_at_unix_ms: None,
                    });
                }
                let mut sends = self.0.lock().unwrap();
                sends.push(r.clone());
                let id = sends.len().to_string();
                let thread = json!([
                    FIXTURE_WORKSPACE,
                    format!("D{}", r.content["external_user"]),
                    id
                ])
                .to_string();
                Ok(DeliveryOutcome::Delivered {
                    receipt: DeliveryReceipt {
                        id,
                        metadata: json!({"thread_ref":thread}),
                    },
                })
            }
        }
        for version in ["v1", "v2", "v3"] {
            let path = std::env::temp_dir().join(format!(
                "notification-upgrade-{version}-{}-{}.sqlite",
                std::process::id(),
                agent360_sdk::unix_time_ms()
            ));
            let open = || -> Result<LaunchConfig> {
                let services = StorageServices::shared(
                    Arc::new(agent360_sdk::SqliteStore::open(&path)?),
                    true,
                );
                let mut config = ApplicationConfig::new(services.run_store);
                config.conversation_store = services.conversation_store;
                config.memory_store = services.memory_store;
                configure(&mut config, false, Models::Fixture)?;
                Ok(config)
            };
            let mut config = open()?;
            if version != "v3" {
                use_retired_release(&mut config, version);
            }
            let mut app = Application::from_config(config)?;
            let sink = Arc::new(Sink::default());
            app.bind_notification_transport(GTM, SLACK, FIXTURE_WORKSPACE, sink.clone())?;
            let caller = VerifiedCaller::new(DEMO_OWNER)?;
            let mut items = vec![];
            for name in ["alice", "bob"] {
                let recipient = app
                    .bind_surface_user(&VerifiedCaller::new(name)?, SLACK, FIXTURE_WORKSPACE, name)?
                    .user_id;
                items.push(json!({"key":name,"input":{"recipient":recipient,"content":{"conversation":{"kind":"new"},"text":name}}}));
            }
            let event = agent360_sdk::IncomingEvent {
                trigger: "notification-test".into(),
                event_id: "batch".into(),
                target: None,
                surface: None,
                thread: None,
                conversation: None,
                payload: json!({"items":items}),
            };
            if version == "v3" {
                let mut bad = event.clone();
                bad.event_id = "denied".into();
                assert_eq!(
                    app.dispatch(bad, &VerifiedCaller::new("other")?, None)?
                        .run
                        .status,
                    RunStatus::Failed
                );
                let mut duplicate = event.clone();
                duplicate.event_id = "duplicate".into();
                duplicate.payload["items"][1]["input"]["recipient"] =
                    duplicate.payload["items"][0]["input"]["recipient"].clone();
                assert_eq!(
                    app.dispatch(duplicate, &caller, None)?.run.status,
                    RunStatus::Failed
                );
                let mut existing = event.clone();
                existing.event_id = "wrong-thread".into();
                existing.payload["items"][1]["input"]["content"]["conversation"] =
                    json!({"kind":"existing","conversation_id":"old"});
                assert_eq!(
                    app.dispatch(existing, &caller, None)?.run.status,
                    RunStatus::Failed
                );
                assert!(sink.0.lock().unwrap().is_empty());
            }
            let first = app.dispatch(event.clone(), &caller, None)?;
            assert_eq!(first.run.status, RunStatus::Paused, "{:?}", first.run);
            drop(app);
            let mut reopened = Application::from_config(open()?)?;
            reopened.bind_notification_transport(GTM, SLACK, FIXTURE_WORKSPACE, sink.clone())?;
            reopened.resume_pending()?;
            let children = reopened.child_runs(&first.run.id, &caller, 0, 10)?.children;
            assert_eq!(children.len(), 2);
            let failed = children
                .iter()
                .find(|c| c.status == RunStatus::Failed)
                .expect("retryable recipient");
            assert_eq!(failed.key, "bob");
            let success = children
                .iter()
                .find(|c| c.status == RunStatus::Succeeded)
                .unwrap();
            assert_eq!(success.key, "alice");
            let sent = reopened.graph_run(&success.run_id)?;
            assert_eq!(
                sent.workflow,
                if version == "v3" {
                    "sdk.delivery.slack-notifications"
                } else {
                    "notification-delivery"
                }
            );
            assert_eq!(sent.release, first.run.release);
            assert!(
                reopened
                    .retry_child(
                        &first.run.id,
                        &failed.run_id,
                        &VerifiedCaller::new("other")?
                    )
                    .is_err()
            );
            assert!(
                reopened
                    .retry_child(&first.run.id, &success.run_id, &caller)
                    .is_err()
            );
            reopened.retry_child(&first.run.id, &failed.run_id, &caller)?;
            reopened.resume_pending()?;
            assert_eq!(reopened.graph_run(&success.run_id)?.output, sent.output);
            for _ in 0..2 {
                let run = reopened.dispatch(event.clone(), &caller, None)?.run;
                assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run);
                assert_eq!(run.id, first.run.id);
                assert_eq!(run.release, first.run.release);
                assert_eq!(
                    run.context.triggered_workflow_id,
                    first.run.context.triggered_workflow_id
                );
                assert_eq!(run.version, if version == "v2" { "2" } else { "1" });
                assert_eq!(
                    run.workflow,
                    if version == "v3" {
                        "sdk.notify-group.notification-test"
                    } else {
                        "notification-batch"
                    }
                );
                if version != "v1" {
                    let result = run.output.unwrap();
                    for i in 0..2 {
                        let child = &result["children"][i];
                        assert_eq!(child["content"]["text"], child["key"]);
                        assert!(child["content"]["a2ui"].is_array());
                    }
                }
            }
            drop(reopened);
            std::fs::remove_file(path).unwrap();
            let sends = sink.0.lock().unwrap();
            assert_eq!(sends.len(), 2);
            assert_ne!(sends[0].recipient, sends[1].recipient);
            assert_ne!(
                sends[0].content["conversation_id"],
                sends[1].content["conversation_id"]
            );
        }
        Ok(())
    }
    #[test]
    fn reviewed_chat_survives_upgrade_and_delivers_once() -> Result<()> {
        for version in ["v1", "v2", "v3"] {
            let previous = version == "v1";
            let store = Arc::new(MemoryRunStore::default());
            let mut config = configuration(store.clone(), true)?;
            if version != "v3" {
                use_retired_release(&mut config, version);
            }
            let caller = VerifiedCaller::new(DEMO_OWNER)?;
            let event = agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: "review".into(),
                target: Some(GTM.into()),
                surface: Some(WEB.into()),
                thread: Some("review".into()),
                conversation: None,
                payload: json!("Hello"),
            };
            let waiting =
                Application::from_config(config)?.dispatch(event.clone(), &caller, None)?;
            assert_eq!(waiting.run.status, RunStatus::WaitingForApproval);
            assert_eq!(waiting.messages.len(), 1);
            let app = Application::from_config(configuration(store, true)?)?;
            app.decide(
                &waiting.run.id,
                if previous {
                    "main/1:answer"
                } else {
                    "main/1:generate-response"
                },
                &caller,
                true,
            )?;
            app.resume_workflow(&waiting.run.id)?;
            for _ in 0..2 {
                let turn = app.dispatch(event.clone(), &caller, None)?;
                assert_eq!(turn.messages.len(), 2);
                assert_eq!(turn.run.status, RunStatus::Succeeded);
                if previous {
                    assert!(!turn.run.steps.contains_key("main/2:reply"));
                } else {
                    let content =
                        &turn.run.steps["main/2:reply"].output.as_ref().unwrap()["content"];
                    assert_eq!(
                        content["text"],
                        turn.run.steps["main/1:generate-response"]
                            .output
                            .clone()
                            .unwrap()
                    );
                    assert_eq!(content["a2ui"], turn.messages[1].content["a2ui"]);
                    assert!(content["a2ui"].is_array());
                }
            }
        }
        Ok(())
    }
    #[test]
    fn previous_generation_only_approval_retains_the_string_contract() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let mut config = configuration(store.clone(), true)?;
        use_retired_release(&mut config, "v2");
        let old = Application::from_config(config)?;
        let run = old.run_workflow(
            GTM_FLOW,
            "pending-v2",
            json!("Hello"),
            Invocation::default(),
        )?;
        assert_eq!(run.status, RunStatus::WaitingForApproval);
        drop(old);
        let app = Application::from_config(configuration(store, true)?)?;
        app.decide(
            &run.id,
            "main/1:generate-response",
            &VerifiedCaller::new(DEMO_OWNER)?,
            true,
        )?;
        let done = app.resume_workflow(&run.id)?;
        assert_eq!(done.version, "3-generation");
        assert_eq!(done.release, run.release);
        assert!(done.output.unwrap().is_string());
        Ok(())
    }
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
        assert_eq!(gtm.release, "gtm-agents-demo-approval-v3");
        assert_eq!(gtm.version, "3-generation");
        let step_key = "main/1:generate-response";
        let step = &app.graph_run("gtm-review")?.steps[step_key];
        assert_eq!(step.node, "generate-response");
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
        assert_eq!(hr.steps[step_key].node, "generate-response");
        assert_eq!(hr.steps[step_key].version, step.version);
        assert!(hr.steps[step_key].approval.is_none());
        Ok(())
    }

    #[test]
    fn chat_intake_asks_only_missing_details_and_preserves_scoped_user_facts() -> Result<()> {
        let store = Arc::new(MemoryRunStore::default());
        let app = Application::from_config(configuration(store, false)?)?;
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        connections::slack::bind_fixture(&app, &caller)?;
        let send = |id: &str, thread: &str, text: &str| {
            app.dispatch(
                agent360_sdk::IncomingEvent {
                    trigger: USER_MESSAGE.into(),
                    event_id: id.into(),
                    target: Some(GTM.into()),
                    surface: Some(SLACK.into()),
                    thread: Some(json!([FIXTURE_WORKSPACE, "D1", thread]).to_string()),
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
                .content["text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let capabilities = send("caps", "form", "What can you do?")?;
        assert!(answer(&capabilities).contains("monthly USD budget"));
        let qualified = send(
            "form-1",
            "form",
            "Northwind Labs\nSeats - 100\nBudget - 5000 USD",
        )?;
        assert!(answer(&qualified).contains("2500"));
        let accepted = send("form-yes", "form", "Yes please")?;
        let agenda = answer(&accepted);
        assert!(
            agenda.contains("Internal demo agenda for Northwind Labs"),
            "expected the verified agenda"
        );
        assert!(agenda.contains("2500") && agenda.contains("100 seats"));
        let recap = send("form-recap", "form", "What was the estimate?")?;
        assert!(answer(&recap).contains("2500"));
        let conversation = app.conversation(&caller, accepted.conversation.as_deref().unwrap())?;
        let history = serde_json::to_value(&conversation.history).unwrap();
        assert_eq!(
            history
                .as_array()
                .unwrap()
                .iter()
                .filter(|entry| entry["kind"] == "tool")
                .count(),
            1
        );
        let wrong = VerifiedCaller::new("another-operator")?;
        assert!(app.conversation(&wrong, &conversation.id).is_err());
        let isolated_yes = send("form-isolated", "other", "Yes please")?;
        assert!(!answer(&isolated_yes).contains("2500"));
        let correction = send("form-change", "form", "What if we need 150 seats?")?;
        assert!(answer(&correction).contains("reassess"));
        assert!(!answer(&correction).contains("2500"));
        let stale = send("form-stale", "form", "Yes please")?;
        assert!(!answer(&stale).contains("2500"));
        let negative = send(
            "form-decline",
            "small",
            "Qualify SmallCo: 3 seats and USD 10 monthly budget",
        )?;
        assert!(answer(&negative).contains("not qualified"));
        let review = send("form-review", "small", "Yes, please!")?;
        assert!(answer(&review).contains("Internal review for SmallCo"));
        assert!(!answer(&review).contains("demo agenda"));
        let unrelated = send("new-topic", "small", "What can you do?")?;
        assert!(!answer(&unrelated).contains("SmallCo"));
        assert!(!answer(&send("after-topic", "small", "Yes")?).contains("SmallCo"));
        let linked = send(
            "form-link",
            "base",
            "Qualify Alpine: 20 seats and USD 600 monthly budget",
        )?;
        app.link_surface(
            &caller,
            linked.conversation.as_deref().unwrap(),
            SLACK,
            &json!([FIXTURE_WORKSPACE, "D1", "linked"]).to_string(),
        )?;
        assert!(!answer(&send("form-other", "linked", "Yes please")?).contains("Alpine"));
        let isolated = send(
            "form-2",
            "unrelated",
            "Northwind Labs\nSeats - 100\nBudget - 5000 USD",
        )?;
        assert!(answer(&isolated).contains("monthly budget"));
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

#[cfg(test)]
mod compatibility;

/// Keep root .env access local to the example. Do not enable model, Slack or
/// database credentials as a side effect of connecting Studio.
pub(crate) fn launch() -> Result<()> {
    use agent360_sdk::settings::{Environment, ProcessEnvironment, SettingOverrides};
    let args: Vec<String> = std::env::args().skip(1).collect();
    let process = ProcessEnvironment;
    #[cfg(unix)]
    if args.first().is_some_and(|arg| arg == "start-api")
        && std::env::var("AGENT360_GTM_PRIVATE_STUDIO").as_deref() == Ok("1")
    {
        let configured = std::env::var(STUDIO_TOKEN).unwrap_or_default();
        let chat =
            std::env::var("AGENT360_EXAMPLE_TOKEN").unwrap_or_else(|_| DEFAULT_TOKEN.to_owned());
        let token = agent360_sdk::bootstrap::developer::studio_token(
            &configured,
            &chat,
            std::path::Path::new("/studio-state"),
        )?;
        let hint = if configured.is_empty() {
            "retrieve token locally with docker compose --profile gtm-agents exec -T example-gtm-agents-harness cat /studio-state/token"
        } else {
            "custom Studio token active"
        };
        eprintln!("GTM Agents Studio http://127.0.0.1:3000 — {hint}");
        return definition()?
            .with_studio_socket("/studio-ipc/admin.sock")
            .run_with(
                args,
                &StudioEnvironment {
                    process: &process,
                    token,
                },
                SettingOverrides::default(),
            );
    }
    let local = args.first().is_some_and(|arg| arg == "start-api")
        && args.get(1).is_none_or(|addr| {
            addr.starts_with("--")
                || addr
                    .parse::<std::net::SocketAddr>()
                    .is_ok_and(|addr| addr.ip().is_loopback())
        });
    let token = if local && process.get(STUDIO_TOKEN).is_none() {
        local_studio_token(
            &std::env::current_dir().map_err(|_| Error("cannot locate workspace".into()))?,
        )?
    } else {
        None
    };
    definition()?.run_with(
        args,
        &LocalEnvironment {
            process: &process,
            token,
        },
        SettingOverrides::default(),
    )
}

const STUDIO_TOKEN: &str = "AGENT360_EXAMPLE_STUDIO_TOKEN";
#[cfg(unix)]
struct StudioEnvironment<'a> {
    process: &'a dyn agent360_sdk::settings::Environment,
    token: SecretString,
}
#[cfg(unix)]
impl agent360_sdk::settings::Environment for StudioEnvironment<'_> {
    fn get(&self, name: &str) -> Option<std::ffi::OsString> {
        if name == STUDIO_TOKEN {
            Some(self.token.expose().into())
        } else {
            self.process.get(name)
        }
    }
}
struct LocalEnvironment<'a> {
    process: &'a dyn agent360_sdk::settings::Environment,
    token: Option<SecretString>,
}
impl agent360_sdk::settings::Environment for LocalEnvironment<'_> {
    fn get(&self, name: &str) -> Option<std::ffi::OsString> {
        self.process.get(name).or_else(|| match name {
            STUDIO_TOKEN => self.token.as_ref().map(|token| token.expose().into()),
            _ => None,
        })
    }
}

fn local_studio_token(cwd: &std::path::Path) -> Result<Option<SecretString>> {
    let Some(root) = cwd.ancestors().find(|dir| {
        dir.join("apps/examples/gtm-agents/Cargo.toml").is_file()
            && dir.join("Cargo.toml").is_file()
    }) else {
        return Ok(None);
    };
    let path = root.join(".env");
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error("cannot read the workspace .env".into())),
    };
    let mut token = None;
    for entry in dotenvy::from_read_iter(file) {
        // Parser errors can include the original line and must stay private.
        let (key, value) = entry.map_err(|_| Error("invalid entry in workspace .env".into()))?;
        if key == STUDIO_TOKEN {
            token = (!value.is_empty()).then(|| SecretString::new(value))
        }
    }
    Ok(token)
}

#[cfg(test)]
mod studio_settings_tests {
    use super::*;
    use agent360_sdk::settings::Environment;
    use std::collections::BTreeMap;
    #[test]
    fn exported_settings_override_the_studio_fallback() {
        let mut process = BTreeMap::new();
        let file = || Some(SecretString::new("file-value"));
        let env = LocalEnvironment {
            process: &process,
            token: file(),
        };
        assert_eq!(env.get(STUDIO_TOKEN), Some("file-value".into()));
        assert_eq!(env.get("GEMINI_API_KEY"), None);
        process.insert(STUDIO_TOKEN.to_string(), "exported".into());
        let env = LocalEnvironment {
            process: &process,
            token: file(),
        };
        assert_eq!(env.get(STUDIO_TOKEN), Some("exported".into()));
    }
}
