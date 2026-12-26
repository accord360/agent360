use crate::agent360_src::fixtures::offline::GtmFixture;
use crate::deployment::constants::GTM_MODEL;
use agent360_sdk::{Model, ModelBinding, ModelProfile};

#[agent360_sdk::model_profile(name = GTM_MODEL)]
pub(crate) fn gtm_model() -> ModelProfile<ModelBinding> {
    ModelProfile::from_binding(|options: &ModelBinding| {
        options.primary(
            || Model::new(GtmFixture, "fixture/gtm"),
            super::defaults::gemini,
        )
    })
    .shared_defaults(agent360_sdk::project_source!("model_profiles/defaults.rs"))
    .fixture(agent360_sdk::project_source!("fixtures/offline.rs"))
}
