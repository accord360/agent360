//! GTM application with offline fixtures and an opt-in Gemini model path.

mod agents;
mod application;
mod connections;
mod constants;
mod demo;
mod tools;
mod workflows;

fn main() -> agent360_sdk::Result<()> {
    agent360_sdk::observability::init_from_env()?;
    agent360_sdk::Application::launch(application::definition()?)
}

mod notifications;
