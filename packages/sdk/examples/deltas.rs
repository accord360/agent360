//! Offline native stream. The provider generates deltas directly on each pull.
use agent360_sdk::{
    DeltaStream, EvidenceEnvironment, FinishReason, Message, ModelCapabilities, ModelDelta,
    ModelEvidence, ModelOperation, ModelProvider, ModelRequest, ModelResponse, ModelResult,
    ModelSupport, Role, StreamingModel, stream_checked,
};

struct Words;
impl ModelProvider for Words {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps = ModelCapabilities::declared(self.descriptor(), "1", model);
        caps.streaming = ModelSupport::Tested(ModelEvidence {
            adapter: "custom",
            version: "1",
            model: "words",
            operation: ModelOperation::Streaming,
            suite: "deltas",
            environment: EvidenceEnvironment::Offline,
            passed: true,
        });
        caps
    }
    fn streaming(&self) -> Option<&dyn StreamingModel> {
        Some(self)
    }
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok(ModelResponse::text(&request.model, "one two"))
    }
}
impl StreamingModel for Words {
    fn start(&self, _: &ModelRequest) -> ModelResult<DeltaStream<'_>> {
        let words = ["one", "two"].into_iter().enumerate().map(|(index, word)| {
            let prefix = if index == 0 { "" } else { " " };
            Ok(ModelDelta::Text(format!("{prefix}{word}")))
        });
        Ok(Box::new(words.chain(std::iter::once(Ok(
            ModelDelta::Finish(FinishReason::Stop),
        )))))
    }
}

fn main() -> ModelResult<()> {
    let request = ModelRequest::new("words", vec![Message::text(Role::User, "count to two")]);
    let expected = Words.complete_checked(&request)?;
    let mut chunks = vec![];
    let response = stream_checked(&Words, &request, |delta| {
        if let ModelDelta::Text(text) = delta {
            chunks.push(text.clone());
        }
    })?;
    assert_eq!(chunks, ["one", " two"]);
    assert_eq!(response, expected);
    Ok(())
}
