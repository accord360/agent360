use agent360_core::telemetry::{self, Signal, TelemetrySink};
use agent360_sdk::{
    Agent, ContentBlock, Invocation, ModelProvider, ModelRequest, ModelResponse, ModelResult, Role,
    execute_report_with_context, prelude::*,
};
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

const SECRET: &str = "private-canary-8351";

#[derive(Default)]
struct Export(Mutex<Vec<Signal>>);
impl TelemetrySink for Export {
    fn record(&self, signal: Signal) {
        self.0.lock().unwrap().push(signal);
    }
}

struct Batch;
impl ModelProvider for Batch {
    fn complete(&self, _: &ModelRequest) -> ModelResult<ModelResponse> {
        let mut response =
            ModelResponse::tool_call("fixture", "one", "echo", json!({"text":"safe"}));
        response.content.push(ContentBlock::ToolCall {
            id: "two".into(),
            name: "echo".into(),
            arguments: json!({"text":SECRET}),
        });
        Ok(response)
    }
}
#[tokio::test]
async fn redact_then_deny_skips_later_processors_and_all_effects_and_keeps_exporters_clean()
-> Result<()> {
    let sink = Arc::new(Export::default());
    assert!(telemetry::install(sink.clone()).is_ok());
    let order = Arc::new(Mutex::new(Vec::new()));
    let mut agent = Agent::new("helper", "help", "fixture");
    for step in 0..3 {
        let record = order.clone();
        agent
            .policy
            .execution
            .processors
            .push(move |stage, frame: Frame<'_>| {
                if stage != Stage::Tool {
                    return ProcessorDecision::Allow;
                }
                record.lock().unwrap().push(step);
                match (step, frame.value["text"].as_str()) {
                    (0, Some(SECRET)) => ProcessorDecision::Redact(vec!["/text".into()]),
                    (1, Some("[REDACTED]")) => ProcessorDecision::Deny,
                    _ => ProcessorDecision::Allow,
                }
            });
    }
    let effects = Arc::new(AtomicUsize::new(0));
    let count = effects.clone();
    let (_, tool) = agent360_sdk::named_tool(
        "echo",
        "echo",
        json!({"type":"object"}),
        move |v: serde_json::Value| {
            count.fetch_add(1, SeqCst);
            Ok(v)
        },
    );
    let ctx = Invocation {
        trace: Some(telemetry::TraceContext::fresh()),
        ..Default::default()
    };
    let report = execute_report_with_context(&agent, &Batch, &[tool.as_ref()], "input", &ctx);
    assert_eq!(report.result.as_ref().unwrap_err().0, "processor denied");
    assert_eq!(*order.lock().unwrap(), [0, 1, 2, 0, 1]);
    assert_eq!(effects.load(SeqCst), 0);
    assert!(report.tools.is_empty());
    let signals = sink.0.lock().unwrap();
    assert!(signals.iter().any(
        |s| s.context.trace_id == ctx.trace.as_ref().unwrap().trace_id
            && s.operation == telemetry::POLICY
            && s.reason == Some(telemetry::Reason::Forbidden)
    ));
    assert!(!serde_json::to_string(&*signals).unwrap().contains(SECRET));
    assert!(!format!("{report:?}").contains(SECRET));
    Ok(())
}

#[tool(args)]
fn echo(text: String) -> String {
    assert_eq!(text, "[REDACTED]");
    SECRET.to_owned()
}
struct Inspect;
impl ModelProvider for Inspect {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        assert!(!format!("{:?}", r.messages).contains(SECRET));
        if r.messages.last().unwrap().role == Role::Tool {
            assert_eq!(
                r.messages.last().unwrap().text_content(),
                json!("[REDACTED]").to_string()
            );
            return Ok(ModelResponse::text("fixture", SECRET));
        }
        Ok(ModelResponse::tool_call(
            "fixture",
            "one",
            "echo",
            json!({"text":SECRET}),
        ))
    }
}
#[tokio::test]
async fn processed_values_reach_approval_tool_next_model_and_persisted_history() -> Result<()> {
    let stages = Arc::new(Mutex::new(Vec::new()));
    let seen = stages.clone();
    let helper = AgentBuilder::new("helper")
        .model(Model::new(Inspect, "fixture"))
        .instructions(SECRET)
        .tool(echo::register())
        .tool_policy(
            ToolPolicy::default()
                .require_approval("echo")
                .approvals(|r| {
                    assert_eq!(r.call.arguments["text"], "[REDACTED]");
                    Some(ToolApproval {
                        request: r.clone(),
                        expires_at_ms: u64::MAX,
                    })
                }),
        )
        .processor(move |stage, frame: Frame<'_>| {
            seen.lock().unwrap().push(stage);
            match stage {
                Stage::Model => ProcessorDecision::Allow,
                Stage::Tool => {
                    assert_eq!(frame.tool, Some("echo"));
                    ProcessorDecision::Redact(vec!["/text".into()])
                }
                _ => ProcessorDecision::Redact(vec![String::new()]),
            }
        })
        .build()?;
    let host = ApplicationBuilder::new("private").agent(helper).build()?;
    let caller = VerifiedCaller::new("one")?;
    let result = host
        .chat("helper", caller.clone(), "thread")?
        .send("hello")
        .await?;
    assert_eq!(result.run.output, Some(json!("[REDACTED]")));
    let c = host
        .application()
        .conversation(&caller, result.conversation.as_ref().unwrap())?;
    assert!(!serde_json::to_string(&c.history).unwrap().contains(SECRET));
    assert_eq!(
        *stages.lock().unwrap(),
        [
            Stage::Input,
            Stage::Context,
            Stage::Model,
            Stage::Tool,
            Stage::ToolResult,
            Stage::Model,
            Stage::Output
        ]
    );
    Ok(())
}

#[tokio::test]
async fn invalid_mask_and_model_denial_fail_before_inference() -> Result<()> {
    for stage in [Stage::Input, Stage::Context, Stage::Model] {
        let helper = AgentBuilder::new("helper")
            .model(Model::new(Inspect, "fixture"))
            .processor(move |current, _: Frame<'_>| {
                if stage != current {
                    ProcessorDecision::Allow
                } else if current == Stage::Input {
                    ProcessorDecision::Redact(vec!["/missing".into()])
                } else {
                    ProcessorDecision::Deny
                }
            })
            .build()?;
        let outcome = helper
            .turn(TurnInput::new(SECRET), TurnLimits::default())
            .await?;
        assert_eq!(outcome.model_calls, 0);
        assert_eq!(outcome.result.unwrap_err().0, "processor denied");
    }
    Ok(())
}
