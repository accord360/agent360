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
    config.runtime.linked_sources = true;
    let app = agent360_sdk::Application::from_config(config)?;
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
