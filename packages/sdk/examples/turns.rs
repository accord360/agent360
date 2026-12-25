//! Offline comparison of direct turns with prompts and keyed session submissions.
use agent360_sdk::prelude::*;

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let agent = AgentBuilder::new("helper")
        .model(Model::new(EchoProvider, "fixture/echo"))
        .tool(echo::register())
        .build()?;
    let limits = TurnLimits {
        max_calls: Some(3),
        ..Default::default()
    };
    let outcome = agent.turn(TurnInput::new("hello"), limits).await?;
    assert_eq!(outcome.finish_reason, TurnFinishReason::Completed);
    assert_eq!(outcome.result?, agent.prompt("hello").await?);

    let host = ApplicationBuilder::new("example").agent(agent).build()?;
    let caller = VerifiedCaller::new("local")?;
    let session = host.session("helper", caller.clone(), "thread")?;
    let id = session.submit("hello", "request-1").await?;
    assert_eq!(id, session.submit("hello", "request-1").await?);
    let run = host.run_handle(id, caller.clone()).inspect()?;
    let mut chat = host.chat("helper", caller, "thread")?;
    assert_eq!(run.output, chat.send("hello").await?.run.output);
    Ok(())
}
