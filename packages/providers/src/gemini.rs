//! Gemini Developer API generateContent adapter; no Vertex or Interactions API.
use crate::{ApiKey, TransportConfig, common::*, reasoning, transport::Transport};
use agent360_core::*;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub struct GeminiProvider {
    transport: Transport,
    key: ApiKey,
}
impl GeminiProvider {
    pub fn new(key: ApiKey) -> ModelResult<Self> {
        Self::with_config(
            key,
            TransportConfig::new("https://generativelanguage.googleapis.com/v1beta/"),
        )
    }
    pub fn with_config(key: ApiKey, config: TransportConfig) -> ModelResult<Self> {
        Ok(Self {
            transport: Transport::new("gemini", config)?,
            key,
        })
    }
}
impl ModelProvider for GeminiProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "gemini",
            text: true,
            tool_calls: true,
            options: GEMINI_OPTIONS,
        }
    }
    fn reasoning_capabilities(&self, model: &str) -> ReasoningCapabilities {
        reasoning::capabilities("gemini", model)
    }
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps = crate::common::capabilities(self.descriptor(), model);
        if model == "gemini-3.5-flash-lite" {
            caps.structured_output = ModelSupport::Tested(ModelEvidence {
                adapter: "gemini",
                version: env!("CARGO_PKG_VERSION"),
                model: "gemini-3.5-flash-lite",
                operation: ModelOperation::StructuredOutput,
                suite: "protocol::gemini_typed_output",
                environment: EvidenceEnvironment::Offline,
                passed: true,
            });
        }
        caps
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
        let p = "gemini";
        validate(r, p)?;
        let model = r.model.strip_prefix("models/").unwrap_or(&r.model);
        if model.is_empty()
            || !model
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err(error(p, ProviderErrorKind::InvalidRequest));
        }
        let mut system = vec![];
        let mut contents: Vec<Value> = vec![];
        let mut native_ids = BTreeMap::new();
        let mut saw_non_system = false;
        for m in &r.messages {
            if m.role == Role::System {
                if saw_non_system {
                    return Err(error(p, ProviderErrorKind::UnsupportedFeature));
                }
                for b in &m.content {
                    if let ContentBlock::Text { text } = b {
                        system.push(json!({"text":text}));
                    }
                }
                continue;
            }
            saw_non_system = true;
            let parts = if let Some(c) = &m.continuation {
                let raw = array(&c.data, "parts", p)?;
                let ids: Vec<String> = serde_json::from_value(c.data["ids"].clone())
                    .map_err(|_| error(p, ProviderErrorKind::InvalidRequest))?;
                let (decoded, real_ids) =
                    telemetry::observe_model(telemetry::PROVIDER_PARSE, |op| {
                        decode_parts(raw, &ids, op)
                    })?;
                if decoded != m.content {
                    return Err(error(p, ProviderErrorKind::InvalidRequest));
                }
                native_ids.extend(real_ids);
                raw.clone()
            } else {
                let mut parts = vec![];
                for b in &m.content {
                    parts.push(match b {
                        ContentBlock::Text { text } => json!({"text":text}),
                        ContentBlock::ToolCall {
                            id,
                            name,
                            arguments,
                        } => {
                            native_ids.insert(id.clone(), true);
                            json!({"functionCall":{"id":id,"name":name,"args":arguments}})
                        }
                        ContentBlock::ToolResult {
                            call_id,
                            name,
                            result,
                            is_error,
                        } => {
                            let response = if *is_error {
                                json!({"error":result})
                            } else if result.is_object() {
                                result.clone()
                            } else {
                                json!({"result":result})
                            };
                            let mut call = json!({"name":name,"response":response});
                            if native_ids.get(call_id) == Some(&true) {
                                call["id"] = json!(call_id);
                            }
                            json!({"functionResponse":call})
                        }
                    });
                }
                parts
            };
            let role = if m.role == Role::Assistant {
                "model"
            } else {
                "user"
            };
            if let Some(last) = contents.last_mut().filter(|v| v["role"] == role) {
                last["parts"]
                    .as_array_mut()
                    .expect("constructed array")
                    .extend(parts);
            } else {
                contents.push(json!({"role":role,"parts":parts}));
            }
        }
        let o = &r.options;
        let mut config = json!({"candidateCount":1});
        if let Some(schema) = r.extensions.get("output_schema") {
            config["responseMimeType"] = json!("application/json");
            config["responseJsonSchema"] = schema.clone();
        }
        if let Some(n) = o.max_output_tokens {
            config["maxOutputTokens"] = json!(n);
        }
        if let Some(n) = o.temperature {
            if n > 2.0 {
                return Err(error(p, ProviderErrorKind::InvalidRequest));
            }
            config["temperature"] = json!(n);
        }
        if let Some(n) = o.top_p {
            config["topP"] = json!(n);
        }
        if !o.stop_sequences.is_empty() {
            if o.stop_sequences.len() > 5 {
                return Err(error(p, ProviderErrorKind::InvalidRequest));
            }
            config["stopSequences"] = json!(o.stop_sequences);
        }
        let mut body = json!({"contents":contents,"generationConfig":config});
        if !system.is_empty() {
            body["systemInstruction"] = json!({"parts":system});
        }
        if !r.tools.is_empty() {
            body["tools"] = json!([{"functionDeclarations":r.tools.iter().map(|t|json!({"name":t.name,"description":t.description,"parametersJsonSchema":t.input_schema})).collect::<Vec<_>>()}]);
            body["toolConfig"] = json!({"functionCallingConfig":match &o.tool_choice{ToolChoice::Auto=>json!({"mode":"AUTO"}),ToolChoice::None=>json!({"mode":"NONE"}),ToolChoice::Required=>json!({"mode":"ANY"}),ToolChoice::Named(n)=>json!({"mode":"ANY","allowedFunctionNames":[n]})}});
        }
        reasoning::apply(p, r, &mut body)?;
        let mut headers = HeaderMap::new();
        headers.insert("x-goog-api-key", self.key.header());
        let v = self.transport.post(
            &["models", &format!("{model}:generateContent")],
            headers,
            &body,
            r.control.as_ref(),
        )?;
        telemetry::observe_model(telemetry::PROVIDER_PARSE, |op| decode(&v, r, op))
    }
}
fn decode_parts(
    raw: &[Value],
    fallback_ids: &[String],
    op: &mut telemetry::Operation,
) -> ModelResult<(Vec<ContentBlock>, BTreeMap<String, bool>)> {
    let p = "gemini";
    let mut content = vec![];
    let mut ids = BTreeMap::new();
    let mut call_index = 0;
    for part in raw {
        let obj = part
            .as_object()
            .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?;
        if obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "text" | "functionCall" | "thought" | "thoughtSignature"
            )
        }) {
            op.reason(telemetry::Reason::GeminiUnknownPart);
            return Err(error(p, ProviderErrorKind::UnsupportedContent));
        }
        if part.get("thought").is_some_and(|v| !v.is_boolean())
            || part.get("thoughtSignature").is_some_and(|v| !v.is_string())
        {
            return Err(error(p, ProviderErrorKind::MalformedResponse));
        }
        if part.get("text").is_some() && part.get("functionCall").is_some() {
            return Err(error(p, ProviderErrorKind::MalformedResponse));
        }
        if let Some(t) = part.get("text") {
            let text = t
                .as_str()
                .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?;
            if part["thought"] != true {
                content.push(ContentBlock::Text { text: text.into() });
            }
        } else if let Some(call) = part.get("functionCall") {
            let native = call.get("id");
            let id = match native {
                Some(v) => v
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?
                    .to_owned(),
                None => fallback_ids
                    .get(call_index)
                    .cloned()
                    .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?,
            };
            if fallback_ids.get(call_index) != Some(&id) {
                return Err(error(p, ProviderErrorKind::MalformedResponse));
            }
            call_index += 1;
            ids.insert(id.clone(), native.is_some());
            let arguments = call.get("args").cloned().unwrap_or_else(|| json!({}));
            content.push(ContentBlock::ToolCall {
                id,
                name: string(call, "name", p)?.into(),
                arguments,
            });
        } else if !part["thoughtSignature"].is_string() {
            op.reason(telemetry::Reason::GeminiEmptyPart);
            return Err(error(p, ProviderErrorKind::UnsupportedContent));
        }
    }
    if call_index != fallback_ids.len() {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    Ok((content, ids))
}
fn decode(
    v: &Value,
    r: &ModelRequest,
    op: &mut telemetry::Operation,
) -> ModelResult<ModelResponse> {
    let p = "gemini";
    if !v["promptFeedback"]["blockReason"].is_null() {
        return Err(error(p, ProviderErrorKind::Refused));
    }
    let candidates = array(v, "candidates", p)?;
    if candidates.len() != 1 {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    let c = &candidates[0];
    if c["safetyRatings"]
        .as_array()
        .is_some_and(|ratings| ratings.iter().any(|x| x["blocked"] == true))
    {
        return Err(error(p, ProviderErrorKind::Refused));
    }
    let finish = match string(c, "finishReason", p)? {
        "STOP" => FinishReason::Stop,
        "MAX_TOKENS" => FinishReason::Length,
        "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" => {
            FinishReason::Refused
        }
        reason => {
            op.reason(match reason {
                "MALFORMED_FUNCTION_CALL" => telemetry::Reason::GeminiMalformedFunctionCall,
                "UNEXPECTED_TOOL_CALL" => telemetry::Reason::GeminiUnexpectedToolCall,
                _ => telemetry::Reason::GeminiFinishOther,
            });
            FinishReason::Other
        }
    };
    // Fail unsuccessful outcomes even if content is absent.
    if finish != FinishReason::Stop {
        if c["finishReason"] == "MALFORMED_FUNCTION_CALL" {
            return Err(error(p, ProviderErrorKind::UnsupportedContent)
                .with_detail("malformed_function_call"));
        }
        return Err(error(
            p,
            match finish {
                FinishReason::Length => ProviderErrorKind::Truncated,
                FinishReason::Refused => ProviderErrorKind::Refused,
                _ => ProviderErrorKind::UnsupportedContent,
            },
        ));
    }
    if c["content"]["role"] != "model" {
        return Err(error(p, ProviderErrorKind::MalformedResponse));
    }
    let parts = array(&c["content"], "parts", p)?;
    let mut used: BTreeSet<String> = r
        .messages
        .iter()
        .flat_map(|m| m.content.iter())
        .filter_map(|b| match b {
            ContentBlock::ToolCall { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    // Reserve every native ID before allocating synthetic IDs.
    for part in parts {
        if let Some(id) = part["functionCall"]["id"].as_str() {
            used.insert(id.to_owned());
        }
    }
    let mut ids = vec![];
    let mut seq = 0;
    for part in parts {
        if part.get("functionCall").is_some() {
            let id = if let Some(id) = part["functionCall"].get("id") {
                id.as_str()
                    .ok_or_else(|| error(p, ProviderErrorKind::MalformedResponse))?
                    .to_owned()
            } else {
                loop {
                    let id = format!("agent360-{}-{seq}", r.messages.len());
                    seq += 1;
                    if used.insert(id.clone()) {
                        break id;
                    }
                }
            };
            ids.push(id);
        }
    }
    let (content, _) = decode_parts(parts, &ids, op)?;
    let has_calls = content
        .iter()
        .any(|b| matches!(b, ContentBlock::ToolCall { .. }));
    let continuation = Some(Continuation {
        provider: p.into(),
        data: json!({"parts":parts,"ids":ids}),
    });
    response(
        v["modelVersion"].as_str().unwrap_or(&r.model),
        content,
        if has_calls {
            FinishReason::ToolCalls
        } else {
            FinishReason::Stop
        },
        usage(
            &v["usageMetadata"],
            [
                "promptTokenCount",
                "candidatesTokenCount",
                "totalTokenCount",
            ],
            p,
        )?,
        v["responseId"].as_str().map(str::to_owned),
        continuation,
        p,
    )
}
