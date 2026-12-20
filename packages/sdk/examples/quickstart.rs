use agent360_sdk::prelude::*;

/// Return the supplied text.
#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let agent = AgentBuilder::new("echo")
        .model(Model::new(EchoProvider, "fixture/echo"))
        .instructions("Echo the input using the echo tool.")
        .tool(echo::register())
        .build()?;
    println!("{}", agent.prompt("Hello, Agent360").await?);
    Ok(())
}
