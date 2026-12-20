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
    let _telemetry = agent360_sdk::observability::start_telemetry()?;
    application::launch()
}

mod notifications;
