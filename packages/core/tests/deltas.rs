use agent360_core::{
    ContentBlock, DeltaStream, EvidenceEnvironment, ExecutionControl, FinishReason, Message,
    ModelCapabilities, ModelDelta, ModelEvidence, ModelOperation, ModelProvider, ModelRequest,
    ModelResponse, ModelResult, ModelSupport, ProviderError, ProviderErrorKind as Kind, Role,
    StreamingModel, stream_checked, unix_time_ms,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

struct Script {
    frames: Vec<ModelResult<ModelDelta>>,
    polls: AtomicUsize,
    native: bool,
}

impl ModelProvider for Script {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps = ModelCapabilities::declared(self.descriptor(), "1", model);
        caps.streaming = ModelSupport::Tested(ModelEvidence {
            adapter: "custom",
            version: "1",
            model: "fixture",
            operation: ModelOperation::Streaming,
            suite: "deltas",
            environment: EvidenceEnvironment::Offline,
            passed: true,
        });
        caps
    }
    fn streaming(&self) -> Option<&dyn StreamingModel> {
        self.native.then_some(self)
    }
    fn complete(&self, _: &ModelRequest) -> ModelResult<ModelResponse> {
        panic!("native operation silently fell back to completion")
    }
}
impl StreamingModel for Script {
    fn start(&self, request: &ModelRequest) -> ModelResult<DeltaStream<'_>> {
        let deadline = request.control.as_ref().unwrap().deadline_unix_ms.unwrap();
        assert!(deadline <= unix_time_ms() + 60_000);
        Ok(Box::new(self.frames.iter().cloned().inspect(|_| {
            self.polls.fetch_add(1, SeqCst);
        })))
    }
}

fn script(frames: Vec<ModelDelta>) -> Script {
    Script {
        frames: frames.into_iter().map(Ok).collect(),
        polls: AtomicUsize::new(0),
        native: true,
    }
}

fn request() -> ModelRequest {
    let mut request = ModelRequest::new("fixture", vec![Message::text(Role::User, "hello")]);
    request
        .options
        .required_operations
        .push(ModelOperation::Streaming);
    request
}
fn start(id: &str) -> ModelDelta {
    ModelDelta::ToolStart {
        id: id.into(),
        name: "echo".into(),
    }
}
fn args(id: &str, fragment: &str) -> ModelDelta {
    ModelDelta::ToolArguments {
        id: id.into(),
        fragment: fragment.into(),
    }
}
fn text() -> ModelDelta {
    ModelDelta::Text("private".into())
}
fn stop() -> ModelDelta {
    ModelDelta::Finish(FinishReason::Stop)
}
fn calls() -> ModelDelta {
    ModelDelta::Finish(FinishReason::ToolCalls)
}

#[test]
fn interleaved_arguments_keep_observer_order_and_first_block_order() -> ModelResult<()> {
    let frames = vec![
        text(),
        start("a"),
        args("a", r#"{"key":"#),
        start("b"),
        args("b", r#"{"key":2}"#),
        args("a", "1"),
        args("a", "}"),
        calls(),
    ];
    let provider = script(frames.clone());
    let mut observed = vec![];
    let response = stream_checked(&provider, &request(), |delta| {
        observed.push(delta.clone());
        assert_eq!(observed.len(), provider.polls.load(SeqCst));
    })?;
    assert_eq!(observed, frames);
    assert_eq!(response.finish_reason, FinishReason::ToolCalls);
    assert_eq!(
        response.content,
        vec![
            ContentBlock::Text {
                text: "private".into()
            },
            ContentBlock::ToolCall {
                id: "a".into(),
                name: "echo".into(),
                arguments: json!({"key":1})
            },
            ContentBlock::ToolCall {
                id: "b".into(),
                name: "echo".into(),
                arguments: json!({"key":2})
            },
        ]
    );
    assert_eq!(provider.complete_checked(&request())?, response);
    Ok(())
}

#[test]
fn cancellation_discards_incomplete_arguments_without_polling_again() {
    let provider = script(vec![start("a"), args("a", "{"), args("a", "}"), calls()]);
    let mut req = request();
    let control = ExecutionControl::default();
    req.control = Some(control.clone());
    let err = stream_checked(&provider, &req, |delta| {
        if matches!(delta, ModelDelta::ToolArguments { .. }) {
            control.cancel();
        }
    })
    .unwrap_err();
    assert_eq!(err.kind, Kind::Cancelled);
    assert_eq!(provider.polls.load(SeqCst), 2);
    assert!(control.deadline_unix_ms.is_none());
}

#[test]
fn missing_native_support_wrong_evidence_and_expiry_fail_before_reads() {
    let mut provider = script(vec![text(), stop()]);
    let mut req = request();
    provider.native = false;
    assert_eq!(
        provider.complete_checked(&req).unwrap_err().kind,
        Kind::UnsupportedFeature
    );
    provider.native = true;
    req.model = "another".into();
    assert_eq!(
        stream_checked(&provider, &req, |_| panic!())
            .unwrap_err()
            .kind,
        Kind::UnsupportedFeature
    );
    req.model = "fixture".into();
    req.control = Some(ExecutionControl::new(Some(0)));
    assert_eq!(
        provider.complete_checked(&req).unwrap_err().kind,
        Kind::DeadlineExceeded
    );
    assert_eq!(provider.polls.load(SeqCst), 0);
}

#[test]
fn malformed_batches_and_trailing_failures_never_emit_finish() {
    for frames in [
        vec![],
        vec![text()],
        vec![stop()],
        vec![text(), stop(), stop()],
        vec![text(), stop(), text()],
        vec![args("unknown", "{}"), calls()],
        vec![start(" "), args(" ", "{}"), calls()],
        vec![start("a"), start("a"), args("a", "{}"), calls()],
        vec![
            start("a"),
            args("a", "{}"),
            start("b"),
            args("b", "{private"),
            calls(),
        ],
        vec![start("a"), args("a", "[]"), calls()],
        vec![start("a"), calls()],
        vec![start("a"), args("a", "{}"), stop()],
        vec![text(), calls()],
    ] {
        assert!(!format!("{frames:?}").contains("private"));
        let err = stream_checked(&script(frames), &request(), |frame| {
            assert!(!matches!(frame, ModelDelta::Finish(_)));
        })
        .unwrap_err();
        assert_eq!(err.kind, Kind::MalformedResponse);
        assert!(!format!("{err:?}").contains("private"));
    }
    let mut provider = script(vec![text(), stop()]);
    provider
        .frames
        .push(Err(ProviderError::new("custom", Kind::Transport)));
    let err = stream_checked(&provider, &request(), |frame| {
        assert!(!matches!(frame, ModelDelta::Finish(_)))
    })
    .unwrap_err();
    assert_eq!(err.kind, Kind::Transport);
}

#[test]
fn stream_bounds_apply_to_all_fragments_including_ids_and_finish() {
    for frames in [
        vec![ModelDelta::Text("x".repeat(1024 * 1024)), text(), stop()],
        vec![start("a"), args("a", &" ".repeat(1024 * 1024)), calls()],
        vec![ModelDelta::Text(String::new()); 4097],
    ] {
        assert_eq!(
            script(frames)
                .complete_checked(&request())
                .unwrap_err()
                .kind,
            Kind::Truncated
        );
    }
}

#[test]
fn terminal_provider_errors_take_precedence_over_partial_arguments() {
    for (reason, kind) in [
        (FinishReason::Length, Kind::Truncated),
        (FinishReason::Refused, Kind::Refused),
        (FinishReason::Other, Kind::UnsupportedContent),
    ] {
        let provider = script(vec![start("a"), args("a", "{"), ModelDelta::Finish(reason)]);
        assert_eq!(
            provider.complete_checked(&request()).unwrap_err().kind,
            kind
        );
    }
}
