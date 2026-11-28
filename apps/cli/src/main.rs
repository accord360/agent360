use agent360_core::{Error, Result, RunStatus, ToolDefinition};
use agent360_providers::EchoProvider;
use agent360_sdk::{Agent, Agent360Harness, TypedTool};
use agent360_server::RunApi;
use agent360_storage::MemoryRunStore;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoInput {
    text: String,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("agent360: {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None | Some("help" | "--help" | "-h") => {
            println!(
                "Agent360 scaffold\n\nUsage: agent360 demo [message]\n\nRuns a deterministic provider and typed echo tool in memory.\nNo network, credentials, persistent storage or GUI required."
            );
            Ok(())
        }
        Some("demo") => {
            let input = args.collect::<Vec<_>>().join(" ");
            let input = if input.is_empty() {
                "Hello, Agent360!"
            } else {
                &input
            };
            let tool = TypedTool::new(
                ToolDefinition {
                    name: "echo".into(),
                    description: "Return the supplied text".into(),
                    input_schema: serde_json::json!({"type":"object", "properties":{"text":{"type":"string"}}, "required":["text"], "additionalProperties":false}),
                },
                |input: EchoInput| Ok(input.text),
            );
            let agent = Agent::new(
                "demo",
                "Use the echo tool, then report its output.",
                "fixture/echo",
            );
            let mut app = Agent360Harness::new(MemoryRunStore::default());
            app.register_agent("demo", agent, &EchoProvider, vec![&tool])?;
            let run = app.run("demo", "demo-1", input)?;
            let api = RunApi::new(&app);
            let snapshot = api.get_run(&run.id)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&snapshot).map_err(|e| Error(e.to_string()))?
            );
            if snapshot.status == RunStatus::Failed {
                return Err(Error(snapshot.error.unwrap_or_default()));
            }
            Ok(())
        }
        Some(command) => Err(Error(format!("unknown command: {command}; use --help"))),
    }
}
