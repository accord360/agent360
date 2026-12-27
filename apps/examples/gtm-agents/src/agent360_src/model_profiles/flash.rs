use agent360_sdk::{ProviderProfile, project_source};

#[agent360_sdk::model_profile(name = "flash")]
pub(crate) fn flash() -> ProviderProfile {
    let model = "gemini-3.6-flash";
    ProviderProfile::new(
        model,
        super::defaults::gemini(model),
        project_source!("model_profiles/defaults.rs"),
    )
}
