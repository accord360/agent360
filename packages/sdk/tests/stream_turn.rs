//! End-to-end fixture for a native stream, tool admission and correlated completion.
use agent360_core::telemetry::{self, Signal, TelemetrySink};
use agent360_sdk::{
    ContentBlock, DeltaStream, EvidenceEnvironment, FinishReason, ModelCapabilities, ModelDelta,
    ModelEvidence, ModelProvider, ModelRequest, ModelResponse, ModelResult, ModelSupport, Role,
    StreamingModel, prelude::*,
};
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Complete,
    Cancel,
    InvalidBatch,
    Deny,
}
struct Native(Case);
impl ModelProvider for Native {
    fn streaming(&self) -> Option<&dyn StreamingModel> {
        Some(self)
    }
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps = ModelCapabilities::declared(self.descriptor(), "1", model);
        caps.streaming = ModelSupport::Tested(ModelEvidence {
            adapter: "custom",
            version: "1",
            model: "fixture",
            operation: ModelOperation::Streaming,
            suite: "stream_turn",
            environment: EvidenceEnvironment::Offline,
            passed: true,
        });
        caps
    }
    fn complete(&self, _: &ModelRequest) -> ModelResult<ModelResponse> {
        panic!("unexpected synchronous fallback")
    }
}
impl StreamingModel for Native {
    fn start(&self, request: &ModelRequest) -> ModelResult<DeltaStream<'_>> {
        use ModelDelta::*;
        let mut events = vec![];
        if request.messages.last().unwrap().role == Role::Tool {
            assert!(
                matches!(request.messages.last().unwrap().content.as_slice(),
                [ContentBlock::ToolResult{call_id,name,result,is_error:false}]
                if call_id=="id-7" && name=="double" && result==&json!(42))
            );
            events.extend([
                Text("forty".into()),
                Text("-two".into()),
                Finish(FinishReason::Stop),
            ]);
        } else {
            events.push(ToolStart {
                id: "id-7".into(),
                name: "double".into(),
            });
            for part in [r#"{"n":"#, "21", "}"] {
                events.push(ToolArguments {
                    id: "id-7".into(),
                    fragment: part.into(),
                });
            }
            if self.0 == Case::InvalidBatch {
                events.push(ToolStart {
                    id: "id-8".into(),
                    name: "double".into(),
                });
                events.push(ToolArguments {
                    id: "id-8".into(),
                    fragment: "{}".into(),
                });
            }
            events.push(Finish(FinishReason::ToolCalls));
        }
        let control = request.control.clone().unwrap();
        Ok(Box::new(events.into_iter().enumerate().map(
            move |(index, event)| {
                if self.0 == Case::Cancel && index == 2 {
                    control.cancel();
                }
                Ok(event)
            },
        )))
    }
}

#[derive(Default)]
struct Recorder(Mutex<Vec<Signal>>);
impl TelemetrySink for Recorder {
    fn record(&self, signal: Signal) {
        self.0.lock().unwrap().push(signal);
    }
}

#[tokio::test]
async fn three_fragments_produce_one_approved_effect_and_one_correlated_completion() -> Result<()> {
    let recorder = Arc::new(Recorder::default());
    assert!(telemetry::install(recorder.clone()).is_ok());
    for case in [Case::Complete, Case::Cancel, Case::InvalidBatch, Case::Deny] {
        recorder.0.lock().unwrap().clear();
        let effects = Arc::new(AtomicUsize::new(0));
        let count = effects.clone();
        let tool = agent360_sdk::named_tool(
            "double",
            "double a number",
            json!({"type":"object","required":["n"],"properties":{"n":{"type":"integer"}}}),
            move |args: serde_json::Value| {
                count.fetch_add(1, SeqCst);
                Ok(args["n"].as_u64().unwrap() * 2)
            },
        );
        let agent = AgentBuilder::new("agent")
            .model(Model::new(Native(case), "fixture").require(ModelOperation::Streaming))
            .tool(tool)
            .tool_policy(
                ToolPolicy::default()
                    .only(["double"])
                    .require_approval("double")
                    .approvals(|r| {
                        (r.call.id == "id-7" && r.call.arguments == json!({"n":21})).then(|| {
                            ToolApproval {
                                request: r.clone(),
                                expires_at_ms: u64::MAX,
                            }
                        })
                    }),
            )
            .processor(move |stage, _: Frame<'_>| {
                if stage == Stage::Tool && case == Case::Deny {
                    ProcessorDecision::Deny
                } else {
                    ProcessorDecision::Allow
                }
            })
            .build()?;
        let outcome = agent
            .turn(
                TurnInput::new("compute"),
                TurnLimits {
                    max_calls: Some(3),
                    ..Default::default()
                },
            )
            .await?;
        let signals = recorder.0.lock().unwrap();
        let agents: Vec<_> = signals
            .iter()
            .filter(|s| s.operation == telemetry::AGENT)
            .collect();
        assert_eq!(agents.len(), 1);
        assert!(
            signals
                .iter()
                .all(|s| s.context.trace_id == agents[0].context.trace_id)
        );
        let tools = signals
            .iter()
            .filter(|s| s.operation == telemetry::TOOL)
            .count();
        if case == Case::Complete {
            assert_eq!(outcome.finish_reason, TurnFinishReason::Completed);
            assert_eq!(outcome.result?, "forty-two");
            assert_eq!(outcome.model_calls, 2);
            assert_eq!(outcome.tools.len(), 1);
            assert_eq!(outcome.tools[0].call_id, "id-7");
            assert_eq!(agents[0].outcome, telemetry::SUCCESS);
            assert_eq!(tools, 1);
            assert_eq!(effects.load(SeqCst), 1);
        } else {
            assert!(outcome.result.is_err());
            assert_eq!(outcome.model_calls, 1);
            assert!(outcome.tools.is_empty());
            assert_eq!(tools, 0);
            assert_eq!(effects.load(SeqCst), 0);
            if case == Case::Cancel {
                assert_eq!(outcome.finish_reason, TurnFinishReason::Cancelled);
            }
        }
    }
    Ok(())
}
