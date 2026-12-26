//! Reviewed generation settings. The host binds the client separately.
use agent360_sdk::{GenerationOptions, ProfileDefaults, Thinking, ThinkingLevel};
pub(crate) const DEFAULT_GEMINI_MODEL: &str = "gemini-3.1-flash-lite";
pub(crate) const GEMINI_PROFILE: &str = "gemini-model";

pub(crate) fn gemini(id: &str) -> ProfileDefaults {
    ProfileDefaults::default()
        .call_ceiling(4)
        .output_limit(1024)
        .options(GenerationOptions {
            max_output_tokens: Some(1024),
            ..Default::default()
        })
        .thinking((id == DEFAULT_GEMINI_MODEL).then_some(Thinking::Level(ThinkingLevel::Minimal)))
}
