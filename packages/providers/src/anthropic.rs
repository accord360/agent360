//! Anthropic Messages adapter. Signed thinking content stays opaque to executors.
use crate::{ApiKey, TransportConfig, common::*, reasoning, transport::Transport};
use agent360_core::*;
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{Value, json};

pub struct AnthropicProvider {
    transport: Transport,
    key: ApiKey,
    version: HeaderValue,
}
impl AnthropicProvider {
    pub fn new(key: ApiKey) -> ModelResult<Self> {
        Self::with_config(
            key,
            TransportConfig::new("https://api.anthropic.com/v1/"),
            "2023-06-01",
        )
    }
    pub fn with_config(key: ApiKey, config: TransportConfig, version: &str) -> ModelResult<Self> {
        if version.is_empty() {
            return Err(error("anthropic", ProviderErrorKind::InvalidConfiguration));
        }
        Ok(Self {
            transport: Transport::new("anthropic", config)?,
            key,
            version: HeaderValue::from_str(version)
                .map_err(|_| error("anthropic", ProviderErrorKind::InvalidConfiguration))?,
        })
    }
}
impl ModelProvider for AnthropicProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "anthropic",
            text: true,
            tool_calls: true,
            options: OPTIONS,
        }
    }
    fn reasoning_capabilities(&self, model: &str) -> ReasoningCapabilities {
        reasoning::capabilities("anthropic", model)
    }
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        crate::common::capabilities(self.descriptor(), model)
    }
    fn validate_options(
        &self,
        model: &str,
        options: &GenerationOptions,
        has_tools: bool,
    ) -> ModelResult<()> {
        let mut request = ModelRequest::new(model, vec![]);
        request.options = options.clone();
        if has_tools {
            request.tools.push(ToolDefinition {
                name: "check".into(),
                description: String::new(),
                input_schema: json!({}),
            });
        }
        reasoning::apply(self.descriptor().id, &request, &mut json!({}))
    }
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        self.preflight(r)?;
        let p = "anthropic";
        validate(r, p)?;
        let mut system = vec![];
        let mut messages: Vec<Value> = vec![];
        let mut saw_non_system = false;
        for m in &r.messages {
            if m.role == Role::System {
                if saw_non_system {
                    return Err(error(p, ProviderErrorKind::UnsupportedFeature));
                }
                for b in &m.content {
                    if let ContentBlock::Text { text } = b {
                        system.push(json!({"type":"text","text":text}));
                    }
                }
                continue;
            }
            saw_non_system = true;
            let blocks = if let Some(c) = &m.continuation {
                let raw = array(&c.data, "content", p)?;
                if decode_content(raw)?.0 != m.content {
                    return Err(error(p, ProviderErrorKind::InvalidRequest));
                }
                raw.clone()
            } else {
                m.content.iter().map(|b|match b {
                    ContentBlock::Text {text}=>json!({"type":"text","text":text}),
                    ContentBlock::ToolCall {id,name,arguments}=>json!({"type":"tool_use","id":id,"name":name,"input":arguments}),
                    ContentBlock::ToolResult {call_id,result,is_error,..}=>json!({"type":"tool_result","tool_use_id":call_id,"content":result.to_string(),"is_error":is_error}),
                }).collect()
            };
            let role = if m.role == Role::Assistant {
                "assistant"
            } else {
                "user"
            };
            if let Some(last) = messages.last_mut().filter(|v| v["role"] == role) {
                last["content"]
                    .as_array_mut()
                    .expect("constructed array")
                    .extend(blocks);
            } else {
                messages.push(json!({"role":role,"content":blocks}));
            }
        }
        if messages.is_empty() || messages[0]["role"] != "user" {
            return Err(error(p, ProviderErrorKind::InvalidRequest));
        }
        let o = &r.options;
        let mut body = json!({"model":r.model,"max_tokens":o.max_output_tokens.unwrap_or(4096),"messages":messages,"stream":false});
        if !system.is_empty() {
            body["system"] = json!(system);
        }
        if let Some(n) = o.temperature {
            if n > 1.0 {
                return Err(error(p, ProviderErrorKind::InvalidRequest));
            }
            body["temperature"] = json!(n);
        }
        if let Some(n) = o.top_p {
            body["top_p"] = json!(n);
        }
        if !o.stop_sequences.is_empty() {
            body["stop_sequences"] = json!(o.stop_sequences);
        }
        if !r.tools.is_empty() {
            body["tools"]=json!(r.tools.iter().map(|t|json!({"name":t.name,"description":t.description,"input_schema":t.input_schema})).collect::<Vec<_>>());
            body["tool_choice"] = match &o.tool_choice {
                ToolChoice::Auto => json!({"type":"auto"}),
                ToolChoice::None => json!({"type":"none"}),
                ToolChoice::Required => json!({"type":"any"}),
                ToolChoice::Named(n) => json!({"type":"tool","name":n}),
            };
        }
        reasoning::apply(p, r, &mut body)?;
        let mut headers = HeaderMap::new();
        headers.insert("x-api-key", self.key.header());
        headers.insert("anthropic-version", self.version.clone());
        let value = self
            .transport
            .post(&["messages"], headers, &body, r.control.as_ref())?;
        agent360_core::telemetry::observe_model(agent360_core::telemetry::PROVIDER_PARSE, |_| {
            decode(&value)
        })
    }
}
fn decode_content(blocks: &[Value]) -> ModelResult<(Vec<ContentBlock>, bool)> {
    let p = "anthropic";
    let mut content = vec![];
    let mut opaque = false;
    for b in blocks {
        match string(b, "type", p)? {
            "text" => content.push(ContentBlock::Text {
                text: b
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?
                    .into(),
            }),
            "tool_use" => content.push(ContentBlock::ToolCall {
                id: string(b, "id", p)?.into(),
                name: string(b, "name", p)?.into(),
                arguments: b["input"].clone(),
            }),
            "thinking" => {
                string(b, "signature", p)?;
                if !b["thinking"].is_string() {
                    return Err(error(p, ProviderErrorKind::MalformedResponse));
                }
                opaque = true;
            }
            "redacted_thinking" => {
                string(b, "data", p)?;
                opaque = true;
            }
            _ => return Err(error(p, ProviderErrorKind::UnsupportedContent)),
        }
    }
    Ok((content, opaque))
}
fn decode(v: &Value) -> ModelResult<ModelResponse> {
    let p = "anthropic";
    if v["type"] != "message" || v["role"] != "assistant" {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    let raw = array(v, "content", p)?;
    let (content, opaque) = decode_content(raw)?;
    let finish = match string(v, "stop_reason", p)? {
        "end_turn" | "stop_sequence" => FinishReason::Stop,
        "tool_use" => FinishReason::ToolCalls,
        "max_tokens" | "model_context_window_exceeded" => FinishReason::Length,
        "refusal" => FinishReason::Refused,
        _ => FinishReason::Other,
    };
    let continuation = opaque.then(|| Continuation {
        provider: p.into(),
        data: json!({"content":raw}),
    });
    response(
        string(v, "model", p)?,
        content,
        finish,
        usage(
            &v["usage"],
            ["input_tokens", "output_tokens", "total_tokens"],
            p,
        )?,
        v["id"].as_str().map(str::to_owned),
        continuation,
        p,
    )
}
