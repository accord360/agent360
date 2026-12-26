//! Provider-independent synchronous model contracts. Credentials stay in adapters.
use crate::{Error, ToolDefinition};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
    },
    ToolResult {
        call_id: String,
        name: String,
        result: Value,
        is_error: bool,
    },
}

/// Opaque adapter-owned state, potentially sensitive. Never contains credentials.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Continuation {
    pub provider: String,
    pub data: Value,
}
impl fmt::Debug for Continuation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Continuation")
            .field("provider", &self.provider)
            .field("data", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: Vec<ContentBlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuation: Option<Continuation>,
}
impl Message {
    pub fn text(role: Role, text: impl Into<String>) -> Self {
        Self {
            role,
            content: vec![ContentBlock::Text { text: text.into() }],
            continuation: None,
        }
    }
    pub fn text_content(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                ContentBlock::Text { text } => Some(text.clone()),
                ContentBlock::ToolResult { result, .. } => Some(result.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }
    pub fn tool_result(id: impl Into<String>, name: impl Into<String>, result: Value) -> Self {
        Self {
            role: Role::Tool,
            content: vec![ContentBlock::ToolResult {
                call_id: id.into(),
                name: name.into(),
                result,
                is_error: false,
            }],
            continuation: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "name", rename_all = "snake_case")]
pub enum ToolChoice {
    #[default]
    Auto,
    None,
    Required,
    Named(String),
}

/// Qualitative model-native preference, never an equivalent cross-provider budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingLevel {
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "value", rename_all = "snake_case")]
pub enum Thinking {
    Disabled,
    Adaptive,
    Level(ThinkingLevel),
    Budget(u32),
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReasoningCapabilities {
    pub efforts: Vec<ReasoningEffort>,
    pub levels: Vec<ThinkingLevel>,
    pub adaptive: bool,
    pub disabled: bool,
    pub budget_range: Option<(u32, u32)>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerationOptions {
    pub reasoning_effort: Option<ReasoningEffort>,
    pub thinking: Option<Thinking>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub stop_sequences: Vec<String>,
    pub tool_choice: ToolChoice,
    /// Optional strict requirements, evaluated locally and never forwarded to vendors.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_operations: Vec<crate::ModelOperation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRequest {
    #[serde(skip)]
    pub control: Option<crate::ExecutionControl>,
    pub model: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDefinition>,
    #[serde(default)]
    pub options: GenerationOptions,
    /// Namespaced, adapter-validated options. Never credentials.
    #[serde(default)]
    pub extensions: Value,
}
impl ModelRequest {
    pub(crate) fn checked_preflight<P: ModelProvider + ?Sized>(
        &self,
        provider: &P,
    ) -> ModelResult<()> {
        let attempt = self.control.as_ref().and_then(|c| c.model_attempt.as_ref());
        provider.preflight(self).inspect_err(|_| {
            if let Some(attempt) = attempt {
                attempt.reject_preflight();
            }
        })?;
        if let Some(control) = &self.control {
            control.check().map_err(ProviderError::from)?;
        }
        if let Some(attempt) = attempt {
            attempt.mark_dispatched();
        }
        Ok(())
    }
    pub fn new(model: impl Into<String>, messages: Vec<Message>) -> Self {
        Self {
            control: None,
            model: model.into(),
            messages,
            tools: vec![],
            options: Default::default(),
            extensions: Value::Null,
        }
    }
    pub fn validate(&self, provider: &str) -> ModelResult<()> {
        let invalid = || ProviderError::new(provider, ProviderErrorKind::InvalidRequest);
        if self.model.trim().is_empty()
            || self.messages.is_empty()
            || self.options.max_output_tokens == Some(0)
            || self
                .options
                .temperature
                .is_some_and(|v| !v.is_finite() || v < 0.0)
            || self
                .options
                .top_p
                .is_some_and(|v| !v.is_finite() || v <= 0.0 || v > 1.0)
            || self.options.stop_sequences.iter().any(String::is_empty)
        {
            return Err(invalid());
        }
        let mut names = BTreeSet::new();
        for t in &self.tools {
            if t.name.is_empty() || !names.insert(&t.name) || !t.input_schema.is_object() {
                return Err(invalid());
            }
        }
        if matches!(&self.options.tool_choice, ToolChoice::Named(n) if !names.contains(n))
            || (self.tools.is_empty() && matches!(self.options.tool_choice, ToolChoice::Required))
        {
            return Err(invalid());
        }
        let mut pending = std::collections::BTreeMap::new();
        let mut used = BTreeSet::new();
        for m in &self.messages {
            if m.content.is_empty() {
                return Err(invalid());
            }
            if let Some(c) = &m.continuation
                && (c.provider != provider || m.role != Role::Assistant)
            {
                return Err(ProviderError::new(
                    provider,
                    ProviderErrorKind::UnsupportedFeature,
                ));
            }
            if !pending.is_empty() && m.role != Role::Tool {
                return Err(invalid());
            }
            for block in &m.content {
                match block {
                    ContentBlock::Text { .. } if m.role != Role::Tool => (),
                    ContentBlock::ToolCall {
                        id,
                        name,
                        arguments,
                    } if m.role == Role::Assistant => {
                        if id.is_empty()
                            || name.is_empty()
                            || !arguments.is_object()
                            || !used.insert(id)
                        {
                            return Err(invalid());
                        }
                        pending.insert(id, name);
                    }
                    ContentBlock::ToolResult { call_id, name, .. } if m.role == Role::Tool => {
                        if pending.remove(call_id) != Some(name) {
                            return Err(invalid());
                        }
                    }
                    _ => return Err(invalid()),
                }
            }
        }
        if !pending.is_empty() {
            return Err(invalid());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    Stop,
    ToolCalls,
    Length,
    Refused,
    Other,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelResponse {
    pub model: String,
    pub content: Vec<ContentBlock>,
    pub finish_reason: FinishReason,
    pub usage: Option<TokenUsage>,
    pub response_id: Option<String>,
    pub continuation: Option<Continuation>,
}
impl ModelResponse {
    pub fn text(model: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            content: vec![ContentBlock::Text { text: text.into() }],
            finish_reason: FinishReason::Stop,
            usage: None,
            response_id: None,
            continuation: None,
        }
    }
    pub fn tool_call(
        model: impl Into<String>,
        id: impl Into<String>,
        name: impl Into<String>,
        arguments: Value,
    ) -> Self {
        Self {
            content: vec![ContentBlock::ToolCall {
                id: id.into(),
                name: name.into(),
                arguments,
            }],
            finish_reason: FinishReason::ToolCalls,
            ..Self::text(model, "")
        }
    }
    pub fn validate(&self, provider: &str) -> ModelResult<()> {
        let kind = match self.finish_reason {
            FinishReason::Length => Some(ProviderErrorKind::Truncated),
            FinishReason::Refused => Some(ProviderErrorKind::Refused),
            FinishReason::Other => Some(ProviderErrorKind::UnsupportedContent),
            _ => None,
        };
        if let Some(k) = kind {
            return Err(ProviderError::new(provider, k));
        }
        let invalid = || ProviderError::new(provider, ProviderErrorKind::MalformedResponse);
        if self.model.is_empty() || self.content.is_empty() {
            return Err(invalid());
        }
        let mut ids = BTreeSet::new();
        let mut has_call = false;
        let mut has_text = false;
        for b in &self.content {
            match b {
                ContentBlock::Text { text } => has_text |= !text.is_empty(),
                ContentBlock::ToolCall {
                    id,
                    name,
                    arguments,
                } => {
                    has_call = true;
                    if id.is_empty() || name.is_empty() || !arguments.is_object() || !ids.insert(id)
                    {
                        return Err(invalid());
                    }
                }
                _ => return Err(invalid()),
            }
        }
        if (!has_call && !has_text)
            || has_call != (self.finish_reason == FinishReason::ToolCalls)
            || self
                .continuation
                .as_ref()
                .is_some_and(|c| c.provider != provider)
        {
            return Err(invalid());
        }
        Ok(())
    }
    pub fn final_text(&self) -> ModelResult<String> {
        self.validate(
            self.continuation
                .as_ref()
                .map_or("custom", |c| c.provider.as_str()),
        )?;
        if self.finish_reason != FinishReason::Stop {
            return Err(ProviderError::new(
                "custom",
                ProviderErrorKind::InvalidRequest,
            ));
        }
        Ok(self
            .content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<String>())
    }
    pub fn assistant_message(&self) -> Message {
        Message {
            role: Role::Assistant,
            content: self.content.clone(),
            continuation: self.continuation.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDescriptor {
    pub id: &'static str,
    pub text: bool,
    pub tool_calls: bool,
    /// Option names the adapter can translate, not a guarantee for every model.
    pub options: &'static [&'static str],
}
impl Default for ProviderDescriptor {
    fn default() -> Self {
        Self {
            id: "custom",
            text: true,
            tool_calls: false,
            options: &[],
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderErrorKind {
    Cancelled,
    DeadlineExceeded,
    InvalidConfiguration,
    InvalidRequest,
    UnsupportedFeature,
    UnsupportedContent,
    Authentication,
    Permission,
    RateLimit,
    Timeout,
    Transport,
    Server,
    MalformedResponse,
    Refused,
    Truncated,
}
/// Safe diagnostics only. Adapters never insert remote bodies, URLs or keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderError {
    pub provider: String,
    pub kind: ProviderErrorKind,
    pub status: Option<u16>,
    /// Static field name only; never a caller value or remote error message.
    pub parameter: Option<&'static str>,
    pub detail: Option<&'static str>,
    pub retry_after_seconds: Option<u64>,
}
impl ProviderError {
    pub fn with_detail(mut self, detail: &'static str) -> Self {
        self.detail = Some(detail);
        self
    }
    pub fn with_parameter(mut self, parameter: &'static str) -> Self {
        self.parameter = Some(parameter);
        self
    }
    pub fn new(provider: impl Into<String>, kind: ProviderErrorKind) -> Self {
        Self {
            provider: provider.into(),
            kind,
            status: None,
            parameter: None,
            detail: None,
            retry_after_seconds: None,
        }
    }
}
impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} provider: {:?}", self.provider, self.kind)?;
        if let Some(detail) = self.detail {
            write!(f, ": {detail}")?;
        }
        if let Some(parameter) = self.parameter {
            write!(f, " (parameter: {parameter})")?;
        }
        if let Some(s) = self.status {
            write!(f, " (HTTP {s})")?;
        }
        Ok(())
    }
}
impl std::error::Error for ProviderError {}
impl From<ProviderError> for Error {
    fn from(e: ProviderError) -> Self {
        match e.kind {
            ProviderErrorKind::Cancelled => return crate::StopReason::Cancelled.error(),
            ProviderErrorKind::DeadlineExceeded => {
                return crate::StopReason::DeadlineExceeded.error();
            }
            _ => {}
        }
        Self(e.to_string())
    }
}
impl From<Error> for ProviderError {
    fn from(error: Error) -> Self {
        Self::new(
            "custom",
            match crate::StopReason::from_error(&error) {
                Some(crate::StopReason::Cancelled) => ProviderErrorKind::Cancelled,
                Some(crate::StopReason::DeadlineExceeded) => ProviderErrorKind::DeadlineExceeded,
                None => ProviderErrorKind::InvalidRequest,
            },
        )
    }
}
pub type ModelResult<T> = std::result::Result<T, ProviderError>;

/// Providers support blocking completion and optional native deltas.
pub trait ModelProvider: Send + Sync {
    /// Implement alongside per-model streaming evidence. Synchronous adapters default to none.
    fn streaming(&self) -> Option<&dyn crate::StreamingModel> {
        None
    }
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor::default()
    }
    fn reasoning_capabilities(&self, _: &str) -> ReasoningCapabilities {
        ReasoningCapabilities::default()
    }
    fn capabilities(&self, model: &str) -> crate::ModelCapabilities {
        let mut caps = crate::ModelCapabilities::declared(self.descriptor(), "unversioned", model);
        caps.reasoning = self.reasoning_capabilities(model);
        caps
    }
    /// Pure compatibility probe. Never contacts a service or opens credentials.
    fn validate_options(
        &self,
        _model: &str,
        options: &GenerationOptions,
        _has_tools: bool,
    ) -> ModelResult<()> {
        if options.max_output_tokens == Some(0)
            || options
                .temperature
                .is_some_and(|x| !(0.0..=2.0).contains(&x))
            || options
                .top_p
                .is_some_and(|x| x <= 0.0 || x > 1.0 || !x.is_finite())
            || options.stop_sequences.iter().any(String::is_empty)
        {
            return Err(ProviderError::new(
                self.descriptor().id,
                ProviderErrorKind::InvalidConfiguration,
            ));
        }
        Ok(())
    }
    fn preflight(&self, request: &ModelRequest) -> ModelResult<()> {
        let caps = self.capabilities(&request.model);
        if caps.adapter != self.descriptor().id || caps.model != request.model {
            return Err(ProviderError::new(
                self.descriptor().id,
                ProviderErrorKind::InvalidConfiguration,
            ));
        }
        caps.require(&request.options.required_operations)?;
        // Existing custom providers may use the legacy default descriptor. Preserve
        // ordinary calls unless the adapter explicitly rules out the operation.
        if caps.text == crate::ModelSupport::Unsupported {
            return Err(
                ProviderError::new(caps.adapter, ProviderErrorKind::UnsupportedFeature)
                    .with_parameter("text"),
            );
        }
        if caps.tool_calls == crate::ModelSupport::Unsupported
            && (!request.tools.is_empty()
                || request
                    .messages
                    .iter()
                    .flat_map(|m| &m.content)
                    .any(|b| !matches!(b, ContentBlock::Text { .. })))
        {
            return Err(
                ProviderError::new(caps.adapter, ProviderErrorKind::UnsupportedFeature)
                    .with_parameter("tool_calls"),
            );
        }
        Ok(())
    }
    fn complete_checked(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        if request
            .options
            .required_operations
            .contains(&crate::ModelOperation::Streaming)
        {
            return crate::stream_checked(self, request, |_| {});
        }
        request.checked_preflight(self)?;
        self.complete(request)
    }
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse>;
}
