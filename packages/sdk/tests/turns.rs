use agent360_sdk::{
    ContentBlock, ExecutionControl, FinishReason, Invocation, ModelProvider, ModelRequest,
    ModelResponse, ModelResult, Tool, ToolDefinition, prelude::*, unix_time_ms,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

struct Script<F>(F);
impl<F: Fn(&ModelRequest) -> ModelResponse + Send + Sync> ModelProvider for Script<F> {
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok((self.0)(request))
    }
}
fn agent(f: impl Fn(&ModelRequest) -> ModelResponse + Send + Sync + 'static) -> AgentBuilder {
    AgentBuilder::new("helper").model(Model::new(Script(f), "fixture"))
}
fn calls(n: usize) -> TurnLimits {
    TurnLimits {
        max_calls: Some(n),
        ..Default::default()
    }
}

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::test]
async fn tool_uses_last_unit_and_no_more_provider_requests_start() -> Result<()> {
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let helper = agent(move |_| {
        count.fetch_add(1, SeqCst);
        ModelResponse::tool_call("fixture", "one", "echo", json!({"text":"ok"}))
    })
    .tool(echo::register())
    .turn_limits(calls(2))
    .build()?;
    let outcome = helper.turn(TurnInput::new("hello"), calls(100)).await?;
    assert_eq!(outcome.finish_reason, TurnFinishReason::BudgetExhausted);
    assert_eq!(outcome.model_finish_reason, Some(FinishReason::ToolCalls));
    assert!(outcome.result.is_err());
    assert_eq!(outcome.tools.len(), 1);
    assert_eq!(outcome.tools[0].result, Some(json!("ok")));
    assert_eq!(outcome.model_calls, 1);
    assert_eq!(requests.load(SeqCst), 1);

    let host = ApplicationBuilder::new("test").agent(helper).build()?;
    let run = host
        .chat("helper", VerifiedCaller::new("a")?, "thread")?
        .send("hello")
        .await?
        .run;
    assert_eq!(run.status, agent360_sdk::RunStatus::Failed);
    assert_eq!(requests.load(SeqCst), 2);
    Ok(())
}

struct Probe {
    deadline: u64,
    control: ExecutionControl,
}
impl Tool for Probe {
    fn definition(&self) -> ToolDefinition {
        echo::register().1.definition()
    }
    fn validate_input(&self, _: &Value) -> Result<()> {
        Ok(())
    }
    fn invoke(&self, _: Value) -> Result<Value> {
        panic!("expected shared control")
    }
    fn invoke_with_context(&self, _: Value, ctx: &Invocation) -> Result<Value> {
        assert_eq!(ctx.deadline_unix_ms, Some(self.deadline));
        assert_eq!(
            ctx.control.as_ref().unwrap().deadline_unix_ms,
            Some(self.deadline)
        );
        self.control.cancel();
        Ok(json!("done"))
    }
}

#[tokio::test]
async fn deadline_and_cancellation_are_shared_with_the_tool() -> Result<()> {
    let deadline = unix_time_ms() + 60_000;
    let control = ExecutionControl::new(Some(deadline + 5_000));
    let helper = agent(move |r| {
        assert_eq!(r.control.as_ref().unwrap().deadline_unix_ms, Some(deadline));
        ModelResponse::tool_call("fixture", "one", "echo", json!({"text":"ok"}))
    })
    .shared_tool(Arc::new(Probe {
        deadline,
        control: control.clone(),
    }))
    .build()?;
    let limits = TurnLimits {
        deadline_unix_ms: Some(deadline),
        ..calls(2)
    };
    let outcome = helper
        .turn(
            TurnInput::new("hello").with_control(control.clone()),
            limits,
        )
        .await?;
    assert_eq!(outcome.finish_reason, TurnFinishReason::Cancelled);
    assert_eq!(outcome.tools.len(), 1);
    assert_eq!(outcome.model_calls, 1);
    assert!(control.check().is_err());
    assert_eq!(control.deadline_unix_ms, Some(deadline + 5_000));

    let expired = TurnInput::new("expired").with_control(ExecutionControl::new(Some(0)));
    let outcome = helper.turn(expired, limits).await?;
    assert_eq!(outcome.finish_reason, TurnFinishReason::DeadlineExceeded);
    assert_eq!(outcome.model_calls, 0);
    Ok(())
}

#[tokio::test]
async fn insufficient_capacity_rejects_whole_batch_and_zero_stops_before_model() -> Result<()> {
    let helper = agent(|_| {
        let mut answer = ModelResponse::tool_call("fixture", "a", "echo", json!({"text":"first"}));
        answer.content.push(ContentBlock::ToolCall {
            id: "b".into(),
            name: "echo".into(),
            arguments: json!({"text":"second"}),
        });
        answer
    })
    .tool(echo::register())
    .build()?;
    for (limits, expected) in [
        (calls(0), 0),
        (
            TurnLimits {
                max_model_calls: Some(0),
                ..calls(3)
            },
            0,
        ),
        (calls(2), 1),
        (
            TurnLimits {
                max_tool_calls: Some(1),
                ..calls(4)
            },
            1,
        ),
    ] {
        let outcome = helper.turn(TurnInput::new("hello"), limits).await?;
        assert_eq!(outcome.finish_reason, TurnFinishReason::BudgetExhausted);
        assert_eq!(outcome.model_calls, expected);
        assert!(outcome.tools.is_empty());
    }
    let helper = AgentBuilder::new("helper")
        .model(Model::new(EchoProvider, "fixture/echo"))
        .tool(echo::register())
        .build()?;
    let outcome = helper
        .turn(
            TurnInput::new("hello"),
            TurnLimits {
                max_tool_calls: Some(1),
                ..calls(3)
            },
        )
        .await?;
    assert_eq!(outcome.finish_reason, TurnFinishReason::Completed);
    assert_eq!(outcome.model_finish_reason, Some(FinishReason::Stop));
    assert_eq!(outcome.model_calls, 2);
    assert_eq!(outcome.tools.len(), 1);
    assert_eq!(outcome.result?, helper.prompt("hello").await?);
    Ok(())
}

#[tokio::test]
async fn validate_schema_before_calls_and_validate_output_before_success() -> Result<()> {
    let helper = agent(|r| ModelResponse::text("fixture", r.messages[1].text_content())).build()?;
    let schema = json!({"type":"integer","minimum":1});
    let input = |text: &str| TurnInput::new(text).with_output_schema(schema.clone());
    let ok = helper.turn(input("1"), calls(1)).await?;
    assert_eq!(ok.finish_reason, TurnFinishReason::Completed);
    assert_eq!(ok.result?, "1");
    for text in ["0", "private-input"] {
        let invalid = helper.turn(input(text), calls(1)).await?;
        assert_eq!(invalid.finish_reason, TurnFinishReason::InvalidOutput);
        assert_eq!(invalid.model_finish_reason, Some(FinishReason::Stop));
        assert!(!invalid.result.unwrap_err().0.contains(text));
    }
    let bad = helper
        .turn(
            TurnInput::new("bad").with_output_schema(json!({"type":"string","pattern":"."})),
            calls(1),
        )
        .await?;
    assert_eq!(bad.model_calls, 0);
    assert!(bad.result.is_err());
    let refused = agent(|_| ModelResponse {
        finish_reason: FinishReason::Refused,
        ..ModelResponse::text("fixture", "hidden")
    })
    .build()?
    .turn(TurnInput::new("hello"), calls(1))
    .await?;
    assert_eq!(refused.finish_reason, TurnFinishReason::Failed);
    assert_eq!(refused.model_finish_reason, Some(FinishReason::Refused));
    assert!(refused.result.is_err());
    Ok(())
}
