use crate::agent360_src::fixtures::offline::HrFixture;
use crate::deployment::constants::HR_MODEL;
use agent360_sdk::{Model, ModelBinding, ModelProfile};

#[agent360_sdk::model_profile(name = HR_MODEL)]
pub(crate) fn hr_model() -> ModelProfile<ModelBinding> {
    ModelProfile::from_binding(|options: &ModelBinding| {
        options.primary(
            || Model::new(HrFixture, "fixture/hr"),
            super::defaults::gemini,
        )
    })
    .shared_defaults(agent360_sdk::project_source!("model_profiles/defaults.rs"))
    .fixture(agent360_sdk::project_source!("fixtures/offline.rs"))
}
