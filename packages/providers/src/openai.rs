//! OpenAI Chat Completions adapter (Responses API is outside this adapter).
use crate::{ApiKey, TransportConfig, common::*, reasoning, transport::Transport};
use agent360_core::*;
use reqwest::header::{AUTHORIZATION, HeaderMap};
use serde_json::{Value, json};

pub struct OpenAiProvider {
    id: &'static str,
    transport: Transport,
    key: ApiKey,
}
impl OpenAiProvider {
    pub fn new(key: ApiKey) -> ModelResult<Self> {
        Self::with_config(key, TransportConfig::new("https://api.openai.com/v1/"))
    }
    pub fn with_config(key: ApiKey, config: TransportConfig) -> ModelResult<Self> {
        Self::build("openai", key, config)
    }

    /// Bearer-authenticated Chat Completions at a custom API root, including its version.
    /// The caller owns the endpoint and must supply credentials intended for that host.
    pub fn compatible(id: &'static str, key: ApiKey, config: TransportConfig) -> ModelResult<Self> {
        crate::custom::check_id(id)?;
        Self::build(id, key, config)
    }

    pub(crate) fn build(
        id: &'static str,
        key: ApiKey,
        config: TransportConfig,
    ) -> ModelResult<Self> {
        Ok(Self {
            id,
            transport: Transport::new(id, config)?,
            key,
        })
    }
}
impl ModelProvider for OpenAiProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: self.id,
            text: true,
            tool_calls: true,
            options: if self.id == "openai" {
                OPENAI_OPTIONS
            } else {
                CHAT_OPTIONS
            },
        }
    }
    fn reasoning_capabilities(&self, model: &str) -> ReasoningCapabilities {
        reasoning::capabilities(self.id, model)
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
        let p = self.id;
        validate(r, p)?;
        let mut messages = vec![];
        for m in &r.messages {
            if m.continuation.is_some() {
                return Err(error(p, ProviderErrorKind::UnsupportedFeature));
            }
            if m.role == Role::Tool {
                for b in &m.content {
                    if let ContentBlock::ToolResult {
                        call_id, result, ..
                    } = b
                    {
                        messages.push(json!({"role":"tool","tool_call_id":call_id,"content":result.to_string()}));
                    }
                }
                continue;
            }
            let mut text = String::new();
            let mut calls = vec![];
            for b in &m.content {
                match b {
                    ContentBlock::Text { text:t }=>text.push_str(t),
                    ContentBlock::ToolCall { id,name,arguments }=>calls.push(json!({"id":id,"type":"function","function":{"name":name,"arguments":arguments.to_string()}})),
                    _=>return Err(error(p,ProviderErrorKind::InvalidRequest)),
                }
            }
            let role = match m.role {
                Role::System => "system",
                Role::User => "user",
                Role::Assistant => "assistant",
                Role::Tool => unreachable!(),
            };
            let mut wire = json!({"role":role,"content":text});
            if !calls.is_empty() {
                wire["tool_calls"] = json!(calls);
            }
            messages.push(wire);
        }
        let mut body = json!({"model":r.model,"messages":messages,"stream":false});
        let o = &r.options;
        if let Some(n) = o.max_output_tokens {
            body["max_completion_tokens"] = json!(n);
        }
        if let Some(n) = o.temperature {
            if n > 2.0 {
                return Err(error(p, ProviderErrorKind::InvalidRequest));
            }
            body["temperature"] = json!(n);
        }
        if let Some(n) = o.top_p {
            body["top_p"] = json!(n);
        }
        if !o.stop_sequences.is_empty() {
            if o.stop_sequences.len() > 4 {
                return Err(error(p, ProviderErrorKind::InvalidRequest));
            }
            body["stop"] = json!(o.stop_sequences);
        }
        if !r.tools.is_empty() {
            body["tools"]=json!(r.tools.iter().map(|t|json!({"type":"function","function":{"name":t.name,"description":t.description,"parameters":t.input_schema}})).collect::<Vec<_>>());
            body["tool_choice"] = match &o.tool_choice {
                ToolChoice::Auto => json!("auto"),
                ToolChoice::None => json!("none"),
                ToolChoice::Required => json!("required"),
                ToolChoice::Named(n) => json!({"type":"function","function":{"name":n}}),
            };
        }
        if p == "openai" {
            body["n"] = json!(1);
            reasoning::apply(p, r, &mut body)?;
        } else if o.reasoning_effort.is_some() || o.thinking.is_some() {
            return Err(error(p, ProviderErrorKind::UnsupportedFeature));
        }
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, self.key.bearer(p)?);
        let value =
            self.transport
                .post(&["chat", "completions"], headers, &body, r.control.as_ref())?;
        agent360_core::telemetry::observe_model(agent360_core::telemetry::PROVIDER_PARSE, |_| {
            decode(p, &value)
        })
    }
}
fn decode(p: &str, v: &Value) -> ModelResult<ModelResponse> {
    let choices = array(v, "choices", p)?;
    if choices.len() != 1 {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    let c = &choices[0];
    let m = &c["message"];
    if m["role"] != "assistant" {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    if !m["refusal"].is_null() {
        return Err(error(p, ProviderErrorKind::Refused));
    }
    if !m["audio"].is_null() || !m["function_call"].is_null() || !m["reasoning_content"].is_null() {
        return Err(error(p, ProviderErrorKind::UnsupportedContent));
    }
    let mut content = vec![];
    match &m["content"] {
        Value::String(s) => content.push(ContentBlock::Text { text: s.clone() }),
        Value::Null => (),
        _ => return Err(error(p, ProviderErrorKind::UnsupportedContent)),
    }
    if let Some(calls) = m.get("tool_calls") {
        for call in calls
            .as_array()
            .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?
        {
            if call["type"] != "function" {
                return Err(error(p, ProviderErrorKind::UnsupportedContent));
            }
            let arguments = serde_json::from_str(string(&call["function"], "arguments", p)?)
                .map_err(|_| error(p, ProviderErrorKind::MalformedResponse))?;
            content.push(ContentBlock::ToolCall {
                id: string(call, "id", p)?.into(),
                name: string(&call["function"], "name", p)?.into(),
                arguments,
            });
        }
    }
    let finish = match string(c, "finish_reason", p)? {
        "stop" => FinishReason::Stop,
        "tool_calls" => FinishReason::ToolCalls,
        "length" => FinishReason::Length,
        "content_filter" => FinishReason::Refused,
        _ => FinishReason::Other,
    };
    response(
        string(v, "model", p)?,
        content,
        finish,
        usage(
            &v["usage"],
            ["prompt_tokens", "completion_tokens", "total_tokens"],
            p,
        )?,
        v["id"].as_str().map(str::to_owned),
        None,
        p,
    )
}
