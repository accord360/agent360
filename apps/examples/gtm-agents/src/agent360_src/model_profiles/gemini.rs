//! Resolve the selected GTM and HR provider only during runtime startup.
use super::defaults::{DEFAULT_GEMINI_MODEL, GEMINI_PROFILE};
use agent360_sdk::{
    ModelBinding, Result,
    launch::Inputs,
    settings::{EnvField, Requirement, ResolvedSettings},
};
use std::sync::Arc;
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelMode {
    #[cfg(test)]
    Fixture,
    Gemini,
}

pub(crate) fn register(
    inputs: &mut Inputs,
) -> impl FnOnce(&ResolvedSettings) -> Result<ModelBinding> + use<> {
    let when_gemini = || Requirement::When {
        active: vec![GEMINI_PROFILE.into()],
        required: vec![GEMINI_PROFILE.into()],
        condition: "Set GEMINI_API_KEY for GTM and HR.".into(),
    };
    let mode = inputs.selector(
        "Model provider",
        EnvField::new(
            "AGENT360_EXAMPLE_MODEL_PROVIDER",
            "Use gemini for GTM and HR. Fixture responses are available only in cargo test.",
            |value| match value {
                #[cfg(test)]
                "fixture" => Some(ModelMode::Fixture),
                "gemini" => Some(ModelMode::Gemini),
                _ => None,
            },
        )
        .with_hint("Use gemini or unset AGENT360_EXAMPLE_MODEL_PROVIDER. For simulated responses run cargo test -p agent360-gtm-agents.")
        .with_default(if cfg!(test) { "fixture" } else { "gemini" }),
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
        )
        .with_hint("Export GEMINI_API_KEY before startup or supply it in the Compose environment."),
        when_gemini(),
    );
    move |settings| {
        let models = match settings.require(&mode)? {
            #[cfg(test)]
            ModelMode::Fixture => ModelBinding::Fixture,
            ModelMode::Gemini => ModelBinding::Provider {
                provider: Arc::new(agent360_providers::GeminiProvider::new(
                    agent360_providers::ApiKey::new(settings.require(&key)?.expose())?,
                )?),
                model: settings.require(&model)?.clone(),
            },
        };
        Ok(models)
    }
}
