use crate::agent360_src::{fixtures::offline::GtmFixture, model_profiles::defaults::Models};
use crate::deployment::constants::GTM_MODEL;
use agent360_sdk::{Model, ModelProfile};

#[agent360_sdk::model_profile(name = GTM_MODEL)]
pub(crate) fn gtm_model() -> ModelProfile<Models> {
    ModelProfile::from_binding(|options: &Models| {
        options.resolve(|| Model::new(GtmFixture, "fixture/gtm"))
    })
    .shared_defaults(agent360_sdk::project_source!("model_profiles/defaults.rs"))
    .fixture(agent360_sdk::project_source!("fixtures/offline.rs"))
}
