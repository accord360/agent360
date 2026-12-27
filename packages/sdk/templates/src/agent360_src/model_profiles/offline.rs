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

#[agent360_sdk::model_profile(name = "offline")]
pub fn offline() -> agent360_sdk::ModelProfile {
    agent360_sdk::ModelProfile::from_binding(|_| Model::new(Offline, "offline"))
}
