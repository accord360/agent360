use agent360_sdk::{ModelBinding, ModelProfile, project_source};

#[agent360_sdk::model_profile(name = "flash-lite")]
pub(crate) fn flash_lite() -> ModelProfile<ModelBinding> {
    ModelProfile::from_binding(|binding: &ModelBinding| {
        binding.primary(
            crate::agent360_src::fixtures::offline::model,
            super::defaults::gemini,
        )
    })
    .shared_defaults(project_source!("model_profiles/defaults.rs"))
    .fixture(project_source!("fixtures/offline.rs"))
}
