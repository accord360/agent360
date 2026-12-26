use crate::agent360_src::{fixtures::offline::HrFixture, model_profiles::defaults::Models};
use crate::deployment::constants::HR_MODEL;
use agent360_sdk::{Model, ModelProfile};

#[agent360_sdk::model_profile(name = HR_MODEL)]
pub(crate) fn hr_model() -> ModelProfile<Models> {
    ModelProfile::from_binding(|options: &Models| {
        options.resolve(|| Model::new(HrFixture, "fixture/hr"))
    })
    .shared_defaults(agent360_sdk::project_source!("model_profiles/defaults.rs"))
    .fixture(agent360_sdk::project_source!("fixtures/offline.rs"))
}
