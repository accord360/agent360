use agent360_sdk::{ProviderProfile, project_source};

#[agent360_sdk::model_profile(name = "flash-lite")]
pub(crate) fn flash_lite() -> ProviderProfile {
    let model = "gemini-3.5-flash-lite";
    ProviderProfile::new(
        model,
        super::defaults::gemini(model),
        project_source!("model_profiles/defaults.rs"),
    )
}
