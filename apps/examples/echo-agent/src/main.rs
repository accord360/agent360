//! Credential-free echo application hosted through the public SDK launch API.
use agent360_providers::EchoProvider;
use agent360_sdk::{
    AgentContext, AgentOptions, Application, ApplicationDefinition, Error, IdentityPolicy,
    JsonSchema, Result, RunApi, RunStatus, VerifiedCaller, settings::SecretString,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(deny_unknown_fields)]
struct EchoInput {
    text: String,
}

/// Return the supplied text.
#[agent360_sdk::tool]
fn echo(input: EchoInput) -> Result<String> {
    Ok(input.text)
}

/// Use the deterministic echo model and tool.
#[agent360_sdk::agent(name = "demo")]
fn demo(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("agent360: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    agent360_sdk::observability::init_from_env()?;
    let caller = VerifiedCaller::new("echo-demo")?;
    let definition = ApplicationDefinition::new("agent360", |_, config| {
        config.agents.push(demo::register(AgentOptions {
            instructions: "Use the echo tool, then report its output.".into(),
            model: "fixture/echo".into(),
            provider: Arc::new(EchoProvider),
            tools: vec![echo::register().1],
            max_model_calls: 8,
            model_options: Default::default(),
            policy: agent360_sdk::AgentPolicy::default(),
        }));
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
