//! Native synchronous model adapters plus a credential-free deterministic fixture.
pub mod anthropic;
pub mod bedrock;
mod common;
mod custom;
pub use custom::provider_fn;
pub mod gemini;
pub mod openai;
mod reasoning;
mod transport;
pub use anthropic::AnthropicProvider;
pub use bedrock::BedrockProvider;
pub use gemini::GeminiProvider;
pub use openai::OpenAiProvider;
pub use transport::{ApiKey, TransportConfig};

use agent360_core::Error;
pub use agent360_core::{
    ContentBlock, EvidenceEnvironment, FinishReason, GenerationOptions, Message, ModelCapabilities,
    ModelEvidence, ModelOperation, ModelProvider, ModelRequest, ModelResponse, ModelResult,
    ModelSupport, ProviderDescriptor, ProviderError, ProviderErrorKind, Role, TokenUsage,
    ToolChoice, ToolDefinition,
};

pub struct EchoProvider;
impl ModelProvider for EchoProvider {
    fn descriptor(&self) -> agent360_core::ProviderDescriptor {
        agent360_core::ProviderDescriptor {
            id: "echo",
            text: true,
            tool_calls: true,
            options: &[],
        }
    }

    fn capabilities(&self, model: &str) -> ModelCapabilities {
        common::capabilities(self.descriptor(), model)
    }
    fn complete(&self, request: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
        self.preflight(request)?;
        request.validate("echo")?;
        let mut options = request.options.clone();
        options.required_operations.clear();
        if options != Default::default()
            || (!request.extensions.is_null() && request.extensions != serde_json::json!({}))
        {
            return Err(agent360_core::ProviderError::new(
                "echo",
                agent360_core::ProviderErrorKind::UnsupportedFeature,
            ));
        }
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => Ok(ModelResponse::tool_call(
                &request.model,
                "call-1",
                "echo",
                serde_json::json!({"text": message.text_content()}),
            )),
            Role::Tool => Ok(ModelResponse::text(
                &request.model,
                format!("Echo tool returned: {}", message.text_content()),
            )),
            _ => Err(Error("echo fixture expects user or tool message".into()).into()),
        }
    }
}
