use super::*;
use agent360_sdk::{ApplicationConfig, MemoryRunStore};

#[test]
fn both_live_agents_use_gemini_flash_lite_with_bounded_low_cost_options() -> Result<()> {
    let provider: Arc<dyn ModelProvider> = Arc::new(agent360_providers::GeminiProvider::new(
        agent360_providers::ApiKey::new("offline-fixture-key")?,
    )?);
    let store = Arc::new(MemoryRunStore::default());
    let mut config: LaunchConfig = ApplicationConfig::new(store.clone());
    config.conversation_store = Some(store.clone());
    config.memory_store = Some(store);
    configure(
        &mut config,
        false,
        ModelBinding::Provider {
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
    assert_eq!(config.runtime.release, "gtm-agents-gemini-v5");
    assert!(config.recovery.is_empty());
    assert!(config.retired_generation.is_empty());
    assert!(config.runtime.selected.prior_tools.is_empty());
    assert_eq!(config.generation_only.len(), 2);
    for registration in &config.agents {
        let agent = registration.agent();
        assert_eq!(agent.model, "gemini-3.5-flash-lite");
        assert_eq!(agent.max_model_calls, 4);
        assert_eq!(
            agent
                .policy
                .execution
                .profiles
                .entries
                .values()
                .map(|b| b.model.clone())
                .collect::<std::collections::BTreeSet<_>>(),
            ["gemini-3.5-flash-lite", "gemini-3.6-flash"]
                .map(String::from)
                .into()
        );
        assert_eq!(agent.model_options.max_output_tokens, Some(1024));
        assert_eq!(
            agent.model_options.thinking,
            Some(Thinking::Level(ThinkingLevel::Minimal))
        );
        assert!(agent.model_options.reasoning_effort.is_none());
    }
    config.runtime.linked_sources = true;
    let app = agent360_sdk::Application::from_config(config)?;
    for key in ["gtm", "hr"] {
        assert_eq!(app.studio_models(key).len(), 2);
        for item in app.model_profiles(key)["eligible"].as_array().unwrap() {
            assert_eq!(item["calls"], 4);
            assert_eq!(item["max_output_tokens"], 1024);
            if item["model"] != DEFAULT_GEMINI_MODEL {
                assert!(item["thinking"].is_null());
            }
        }
    }
    let candidate = app.git_candidate(agent360_sdk::git::Build {
        application: APPLICATION_KEY.into(),
        repository: "fixture".into(),
        root: ".".into(),
        commit: "c".repeat(40),
        artifact: "a".repeat(64),
    })?;
    assert!(
        !serde_json::to_string(&candidate)
            .unwrap()
            .contains("offline-fixture-key")
    );
    for key in ["agent/gtm", "agent/hr"] {
        assert_eq!(candidate.components[key].config["max_model_calls"], 8);
        assert_eq!(app.reviewed_values(key)?["effective_limit"], 4);
    }
    Ok(())
}

#[test]
fn model_override_does_not_force_an_incompatible_thinking_level() -> Result<()> {
    let provider: Arc<dyn ModelProvider> = Arc::new(agent360_providers::GeminiProvider::new(
        agent360_providers::ApiKey::new("offline-fixture-key")?,
    )?);
    let store = Arc::new(MemoryRunStore::default());
    let mut config: LaunchConfig = ApplicationConfig::new(store.clone());
    config.conversation_store = Some(store.clone());
    config.memory_store = Some(store);
    configure(
        &mut config,
        false,
        ModelBinding::Provider {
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

#[test]
fn profile_inputs_are_explicit_and_cannot_enable_other_deployments() -> Result<()> {
    let normal = inventory()?;
    assert!(!normal.startup_storage(false)?.require_durable);
    assert!(normal.startup_storage(true)?.require_durable);
    assert!(normal.build().is_err());
    assert!(inventory()?.bind_deployment(&"foreign").is_err());
    let project = inspect_project(&ModelBinding::Fixture, true)?;
    for key in ["gtm", "hr"] {
        let selected = project.agent(key)?;
        let agent = selected.definition();
        assert_eq!(agent.model, format!("fixture/{key}"));
        assert!(agent.policy.studio_models.is_empty());
        assert_eq!(agent.policy.execution.profiles.entries.len(), 1);
        assert_eq!(agent.max_model_calls, 8);
        let index = project.source_index()?;
        assert_eq!(
            index.references[&format!("model/{key}")],
            [
                "model-choice/flash-lite".to_string(),
                "model-choice/flash".into()
            ]
        );
        assert_eq!(
            index.components["model-choice/flash-lite"],
            ["src/agent360_src/model_profiles/flash_lite.rs"]
        );
    }
    Ok(())
}
