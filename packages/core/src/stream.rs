//! Pull-based provider deltas. Partial content is private and never authorizes a tool.
use crate::{
    ContentBlock, FinishReason, ModelOperation, ModelProvider, ModelRequest, ModelResponse,
    ModelResult, ProviderError, ProviderErrorKind, unix_time_ms,
};
use std::{collections::BTreeMap, fmt};

const MAX_DELTAS: usize = 4096;
const MAX_BYTES: usize = 1024 * 1024;
const MAX_DURATION_MS: u64 = 60_000;

/// Ordered native fragments for one model response. A call starts once, followed
/// by one or more JSON fragments tagged with the same ID. Finish must be last.
#[derive(Clone, PartialEq, Eq)]
pub enum ModelDelta {
    Text(String),
    ToolStart { id: String, name: String },
    ToolArguments { id: String, fragment: String },
    Finish(FinishReason),
}

impl fmt::Debug for ModelDelta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(_) => f.write_str("Text([REDACTED])"),
            Self::ToolStart { .. } => f.write_str("ToolStart([REDACTED])"),
            Self::ToolArguments { .. } => f.write_str("ToolArguments([REDACTED])"),
            Self::Finish(reason) => f.debug_tuple("Finish").field(reason).finish(),
        }
    }
}

impl ModelDelta {
    fn bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::ToolStart { id, name } => id.len() + name.len(),
            Self::ToolArguments { id, fragment } => id.len() + fragment.len(),
            Self::Finish(_) => 0,
        }
    }
}

pub type DeltaStream<'a> = Box<dyn Iterator<Item = ModelResult<ModelDelta>> + 'a>;

/// Adapter seam. Use stream_checked as a consumer. Implementations must bound
/// wire reads and honor the supplied execution control during blocking I/O.
pub trait StreamingModel: Send + Sync {
    fn start(&self, request: &ModelRequest) -> ModelResult<DeltaStream<'_>>;
}

enum Pending {
    Text(String),
    Call {
        id: String,
        name: String,
        json: String,
    },
}

/// Pull one response with backpressure. The observer is a trusted, private
/// recipient of provisional data, before application policy and schema checks.
/// A finish is observed only after successful assembly, validation and EOF.
/// Never dispatch from this observer. Use the agent loop for authorized tools.
pub fn stream_checked<P: ModelProvider + ?Sized>(
    provider: &P,
    request: &ModelRequest,
    mut observe: impl FnMut(&ModelDelta),
) -> ModelResult<ModelResponse> {
    let adapter = provider.descriptor().id;
    let mut request = request.clone();
    let control = request.control.get_or_insert_with(Default::default);
    let ceiling = unix_time_ms().saturating_add(MAX_DURATION_MS);
    control.deadline_unix_ms = Some(control.deadline_unix_ms.unwrap_or(ceiling).min(ceiling));
    let control = control.clone();
    let check = || {
        control
            .check()
            .map_err(|error| ProviderError::new(adapter, ProviderError::from(error).kind))
    };
    check()?;
    request.validate(adapter)?;
    request.checked_preflight(provider)?;
    let caps = provider.capabilities(&request.model);
    if caps.adapter != adapter || caps.model != request.model {
        return Err(ProviderError::new(
            adapter,
            ProviderErrorKind::InvalidConfiguration,
        ));
    }
    caps.require(&[ModelOperation::Streaming])?;
    let source = provider.streaming().ok_or_else(|| {
        ProviderError::new(adapter, ProviderErrorKind::UnsupportedFeature)
            .with_parameter("streaming")
    })?;
    check()?;
    let stream = source.start(&request);
    check()?;
    let mut stream = stream?;

    let malformed = || ProviderError::new(adapter, ProviderErrorKind::MalformedResponse);
    let over_limit = || {
        ProviderError::new(adapter, ProviderErrorKind::Truncated)
            .with_detail("stream limit exceeded")
    };
    let mut blocks = Vec::new();
    let mut calls = BTreeMap::<String, usize>::new();
    let mut bytes = MAX_BYTES;
    let mut frames = MAX_DELTAS;
    let reason = loop {
        check()?;
        let next = stream.next();
        check()?;
        let delta = next.ok_or_else(malformed)??;
        frames = frames.checked_sub(1).ok_or_else(over_limit)?;
        bytes = bytes.checked_sub(delta.bytes()).ok_or_else(over_limit)?;
        match &delta {
            ModelDelta::Text(text) => match blocks.last_mut() {
                Some(Pending::Text(last)) => last.push_str(text),
                _ => blocks.push(Pending::Text(text.clone())),
            },
            ModelDelta::ToolStart { id, name } => {
                if id.trim().is_empty()
                    || name.trim().is_empty()
                    || calls.insert(id.clone(), blocks.len()).is_some()
                {
                    return Err(malformed());
                }
                blocks.push(Pending::Call {
                    id: id.clone(),
                    name: name.clone(),
                    json: String::new(),
                });
            }
            ModelDelta::ToolArguments { id, fragment } => {
                let index = *calls.get(id).ok_or_else(malformed)?;
                let Some(Pending::Call { json, .. }) = blocks.get_mut(index) else {
                    return Err(malformed());
                };
                json.push_str(fragment);
            }
            ModelDelta::Finish(reason) => break *reason,
        }
        observe(&delta);
    };
    // Never commit a truncated batch, a second finish, or a late transport failure.
    check()?;
    let trailing = stream.next();
    check()?;
    if trailing.transpose()?.is_some() {
        return Err(malformed());
    }
    let mut response = ModelResponse {
        model: request.model,
        content: Vec::with_capacity(blocks.len()),
        finish_reason: reason,
        usage: None,
        response_id: None,
        continuation: None,
    };
    // A provider truncation or refusal may leave partial arguments. Preserve
    // that terminal classification instead of trying to parse incomplete JSON.
    if !matches!(reason, FinishReason::Stop | FinishReason::ToolCalls) {
        response.validate(adapter)?;
    }
    for block in blocks {
        response.content.push(match block {
            Pending::Text(text) => ContentBlock::Text { text },
            Pending::Call { id, name, json } => ContentBlock::ToolCall {
                id,
                name,
                arguments: serde_json::from_str(&json).map_err(|_| malformed())?,
            },
        });
    }
    response.validate(adapter)?;
    check()?;
    observe(&ModelDelta::Finish(reason));
    check()?;
    Ok(response)
}
