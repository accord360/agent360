//! Offline comparison of an ordinary prompt and a masked prompt.
use agent360_sdk::prelude::*;

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let agent = || {
        AgentBuilder::new("helper")
            .model(Model::new(EchoProvider, "fixture/echo"))
            .tool(echo::register())
    };
    let plain = agent().build()?.prompt("[REDACTED]").await?;
    let protected = agent()
        .processor(|stage, _: Frame<'_>| match stage {
            Stage::Input => ProcessorDecision::Redact(vec![String::new()]),
            _ => ProcessorDecision::Allow,
        })
        .build()?;
    assert_eq!(protected.prompt("private").await?, plain);
    Ok(())
}
