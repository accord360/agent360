//! Provider adapter boundary. EchoProvider is a deterministic fixture, not an LLM.
use agent360_contracts::{Error, ModelProvider, ModelRequest, ModelResponse, Result, Role};

pub struct EchoProvider;
impl ModelProvider for EchoProvider {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => Ok(ModelResponse::ToolCall {
                name: "echo".into(),
                arguments: serde_json::json!({"text": message.content}),
            }),
            Role::Tool => Ok(ModelResponse::Text {
                text: format!("Echo tool returned: {}", message.content),
            }),
            _ => Err(Error("echo fixture expects user or tool message".into())),
        }
    }
}
