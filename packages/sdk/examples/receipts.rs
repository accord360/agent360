//! Run offline. Compare a checked tool receipt to the ordinary agent loop.
use agent360_sdk::{Agent, Invocation, execute_report, prelude::*};
use serde_json::json;

#[tool(args)]
fn echo(text: String) -> String {
    text
}

fn main() -> Result<()> {
    let mut agent = Agent::new("helper", "help", "fixture/echo");
    agent.policy.execution.tools = ToolPolicy::default().only(["echo"]);
    let context = Invocation::default();
    let (_, tool) = echo::register();
    let mut registry = ToolRegistry::new(&agent, &[tool.as_ref()], &context)?;
    let mut batch = registry.authorize_batch(vec![ToolCall {
        id: "call-1".into(),
        name: "echo".into(),
        arguments: json!({"text":"hello"}),
    }])?;
    let receipt = ToolRegistry::invoke(batch.remove(0))?;
    let report = execute_report(&agent, &EchoProvider, &[tool.as_ref()], "hello", None);
    report.result?;
    assert_eq!(receipt.request.call.id, report.tools[0].call_id);
    assert_eq!(Some(receipt.result?), report.tools[0].result);
    Ok(())
}
