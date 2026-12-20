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
    // No provider extensions are accepted until they have a tested allowlist.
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
