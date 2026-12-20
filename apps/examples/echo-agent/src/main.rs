//! Credential-free echo application hosted through the public SDK launch API.
use agent360_sdk::{
    Application, ApplicationDefinition, Error, IdentityPolicy, RunApi, RunStatus, prelude::*,
    settings::SecretString,
};

/// Return the supplied text.
#[tool(args)]
fn echo(text: String) -> String {
    text
}

fn main() {
    if let Err(error) = run() {
        eprintln!("agent360: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    agent360_sdk::observability::init_from_env()?;
    let _telemetry = agent360_sdk::observability::start_telemetry()?;
    let caller = VerifiedCaller::new("echo-demo")?;
    let definition = ApplicationDefinition::new("agent360", |_, config| {
        config.agents.push(
            AgentBuilder::new("demo")
                .instructions("Use the echo tool, then report its output.")
                .model(Model::new(EchoProvider, "fixture/echo"))
                .tool(echo::register())
                .build()?
                .registration(),
        );
        Ok(())
    })
    .with_identity(
        IdentityPolicy::new()
            .with_local_caller(caller.clone())
            .with_demo_bearer(caller, SecretString::new("echo-demo-token")),
    )
    .with_demo_arguments(|app, _, arguments| {
        let input = arguments.join(" ");
        let input = if input.is_empty() {
            "Hello, Agent360!"
        } else {
            &input
        };
        let run = app.run("demo", "demo-1", input)?;
        let snapshot = RunApi::new(&app).get_run(&run.id)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&snapshot).map_err(|e| Error(e.to_string()))?
        );
        if snapshot.status == RunStatus::Failed {
            return Err(Error(snapshot.error.unwrap_or_default()));
        }
        Ok(())
    });
    Application::launch(definition)
}
