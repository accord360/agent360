use agent360_sdk::{Model, ModelProvider, ModelRequest, ModelResponse, ModelResult, Role};

struct Offline;
impl ModelProvider for Offline {
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        // Intentionally ask both agents for the same call to exercise enforcement.
        if let Some(result) = request.messages.last().filter(|m| m.role == Role::Tool) {
            return Ok(ModelResponse::text(&request.model, result.text_content()));
        }
        Ok(ModelResponse::tool_call(
            &request.model,
            "demo",
            "double",
            serde_json::json!({"value": 21}),
        ))
    }
}

pub fn model() -> Model {
    Model::new(Offline, "offline")
}
