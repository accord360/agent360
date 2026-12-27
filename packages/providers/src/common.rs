use agent360_core::*;
use serde_json::Value;

pub(crate) const OPTIONS: &[&str] = &[
    "max_output_tokens",
    "temperature",
    "top_p",
    "stop_sequences",
    "tool_choice",
    "reasoning_effort",
    "thinking",
];
pub(crate) const CHAT_OPTIONS: &[&str] = &[
    "max_output_tokens",
    "temperature",
    "top_p",
    "stop_sequences",
    "tool_choice",
];
pub(crate) const OPENAI_OPTIONS: &[&str] = &[
    "max_output_tokens",
    "temperature",
    "top_p",
    "stop_sequences",
    "tool_choice",
    "reasoning_effort",
];
pub(crate) const GEMINI_OPTIONS: &[&str] = &[
    "max_output_tokens",
    "temperature",
    "top_p",
    "stop_sequences",
    "tool_choice",
    "thinking",
];
pub(crate) fn error(provider: &str, kind: ProviderErrorKind) -> ProviderError {
    ProviderError::new(provider, kind)
}
pub(crate) fn string<'a>(v: &'a Value, key: &str, provider: &str) -> ModelResult<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| error(provider, ProviderErrorKind::MalformedResponse))
}
pub(crate) fn array<'a>(v: &'a Value, key: &str, provider: &str) -> ModelResult<&'a Vec<Value>> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| error(provider, ProviderErrorKind::MalformedResponse))
}
pub(crate) fn validate(request: &ModelRequest, provider: &str) -> ModelResult<()> {
    request.validate(provider)?;
    if provider == "gemini"
        && request
            .options
            .required_operations
            .contains(&ModelOperation::StructuredOutput)
    {
        if request.tools.is_empty()
            && request.extensions.as_object().is_some_and(|map| {
                map.len() == 1 && map.get("output_schema").is_some_and(Value::is_object)
            })
        {
            return Ok(());
        }
        return Err(error(provider, ProviderErrorKind::UnsupportedFeature)
            .with_parameter("structured_output"));
    }
    if !request.extensions.is_null() && request.extensions.as_object().is_none_or(|o| !o.is_empty())
    {
        return Err(error(provider, ProviderErrorKind::UnsupportedFeature));
    }
    Ok(())
}
pub(crate) fn usage(v: &Value, keys: [&str; 3], provider: &str) -> ModelResult<Option<TokenUsage>> {
    if v.is_null() {
        return Ok(None);
    }
    if !v.is_object() {
        return Err(error(provider, ProviderErrorKind::MalformedResponse));
    }
    let count = |key: &str| -> ModelResult<Option<u64>> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(n) => n
                .as_u64()
                .map(Some)
                .ok_or_else(|| error(provider, ProviderErrorKind::MalformedResponse)),
        }
    };
    Ok(Some(TokenUsage {
        input_tokens: count(keys[0])?,
        output_tokens: count(keys[1])?,
        total_tokens: count(keys[2])?,
    }))
}
pub(crate) fn response(
    model: &str,
    content: Vec<ContentBlock>,
    finish_reason: FinishReason,
    usage: Option<TokenUsage>,
    response_id: Option<String>,
    continuation: Option<Continuation>,
    provider: &str,
) -> ModelResult<ModelResponse> {
    let response = ModelResponse {
        model: model.into(),
        content,
        finish_reason,
        usage,
        response_id,
        continuation,
    };
    response.validate(provider)?;
    Ok(response)
}

/// Protocol fixtures exercise these exact bindings. These are adapter tests,
/// independent of the credentials, availability or behavior of any live service.
pub(crate) fn capabilities(descriptor: ProviderDescriptor, model: &str) -> ModelCapabilities {
    let adapter = descriptor.id;
    let mut caps = ModelCapabilities::declared(descriptor, env!("CARGO_PKG_VERSION"), model);
    caps.reasoning = crate::reasoning::capabilities(adapter, model);
    caps.image_input = ModelSupport::Unsupported;
    caps.streaming = ModelSupport::Unsupported;
    caps.structured_output = ModelSupport::Unsupported;
    let tested_model = match adapter {
        "openai" => "o3",
        "anthropic" => "claude-sonnet-4-5",
        "gemini" => "gemini-2.5-flash",
        "bedrock" => "openai.gpt-oss-120b-1:0",
        "echo" => "fixture/echo",
        _ => return caps,
    };
    if model == tested_model {
        let tested = |operation| {
            ModelSupport::Tested(ModelEvidence {
                adapter,
                version: "0.1.0",
                model: tested_model,
                operation,
                suite: "protocol::negotiated_text_and_tool_roundtrips",
                environment: EvidenceEnvironment::Offline,
                passed: true,
            })
        };
        caps.text = tested(ModelOperation::Text);
        caps.tool_calls = tested(ModelOperation::ToolCalls);
    }
    caps
}
