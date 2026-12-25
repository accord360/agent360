//! Resolve the selected provider into one model per named profile.
use super::offline::{GtmFixture, HrFixture};
use agent360_sdk::{GenerationOptions, Model, ModelProvider, Thinking, ThinkingLevel};
use std::sync::Arc;
pub(crate) const DEFAULT_GEMINI_MODEL: &str = "gemini-3.1-flash-lite";
pub(crate) const GEMINI_PROFILE: &str = "gemini-model";

pub(crate) enum Models {
    Fixture,
    Gemini {
        provider: Arc<dyn ModelProvider>,
        model: String,
    },
}
impl Models {
    pub(crate) fn live(&self) -> bool {
        matches!(self, Self::Gemini { .. })
    }
    pub(crate) fn ceiling(&self) -> usize {
        if self.live() { 4 } else { 8 }
    }
    pub(crate) fn alternatives(&self) -> Vec<&'static str> {
        if self.live() {
            vec![
                DEFAULT_GEMINI_MODEL,
                "gemini-3.5-flash-lite",
                "gemini-3.6-flash",
            ]
        } else {
            vec![]
        }
    }
    pub(crate) fn gtm(&self) -> Model {
        self.resolve(|| Model::new(GtmFixture, "fixture/gtm"))
    }
    pub(crate) fn hr(&self) -> Model {
        self.resolve(|| Model::new(HrFixture, "fixture/hr"))
    }
    fn resolve(&self, fixture: impl FnOnce() -> Model) -> Model {
        match self {
            Self::Fixture => fixture(),
            Self::Gemini { provider, model } => Model::shared(provider.clone(), model.clone())
                .options(GenerationOptions {
                    max_output_tokens: Some(1024),
                    thinking: (model == DEFAULT_GEMINI_MODEL)
                        .then_some(Thinking::Level(ThinkingLevel::Minimal)),
                    ..Default::default()
                }),
        }
    }
}
