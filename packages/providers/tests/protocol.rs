use agent360_core::*;
use agent360_providers::*;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Debug)]
struct Captured {
    head: String,
    body: Value,
}
struct Server {
    config: TransportConfig,
    seen: Arc<Mutex<Vec<Captured>>>,
    join: Option<thread::JoinHandle<()>>,
}
impl Server {
    fn new(responses: Vec<(u16, Value)>) -> Self {
        Self::raw(
            responses
                .into_iter()
                .map(|(s, v)| (s, v.to_string(), String::new(), Duration::ZERO))
                .collect(),
        )
    }
    fn raw(responses: Vec<(u16, String, String, Duration)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut config =
            TransportConfig::new(format!("http://{}/v1/", listener.local_addr().unwrap()));
        config.allow_loopback_http = true;
        let seen = Arc::new(Mutex::new(vec![]));
        let captured = seen.clone();
        let join = thread::spawn(move || {
            for (status, body, extra, delay) in responses {
                // The listener starts before TLS and proxy discovery in the client.
                // Bound fixture startup separately from request and body timeouts.
                let deadline = Instant::now() + Duration::from_secs(60);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((s, _)) => break s,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            if Instant::now() > deadline {
                                return;
                            }
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(e) => panic!("{e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let (head, body_value) = read_request(&mut stream);
                captured.lock().unwrap().push(Captured {
                    head,
                    body: body_value,
                });
                thread::sleep(delay);
                let response = if extra.contains("Transfer-Encoding") {
                    format!(
                        "HTTP/1.1 {status} Test\r\nConnection: close\r\n{extra}\r\n{:X}\r\n{body}\r\n0\r\n\r\n",
                        body.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                        body.len()
                    )
                };
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Self {
            config,
            seen,
            join: Some(join),
        }
    }
    fn finish(mut self) -> Vec<Captured> {
        self.join.take().unwrap().join().unwrap();
        Arc::try_unwrap(self.seen).unwrap().into_inner().unwrap()
    }
}
fn read_request(stream: &mut TcpStream) -> (String, Value) {
    let mut bytes = vec![];
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0);
        bytes.extend_from_slice(&buf[..n]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8(bytes[..end].to_vec()).unwrap();
            let length = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse::<usize>().unwrap())
                })
                .unwrap();
            if bytes.len() >= end + 4 + length {
                return (
                    head,
                    serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap(),
                );
            }
        }
    }
}
fn provider(kind: &str, config: TransportConfig) -> Box<dyn ModelProvider> {
    let key = ApiKey::new("offline-secret").unwrap();
    match kind {
        "bedrock" => Box::new(BedrockProvider::with_config(key, config).unwrap()),
        "openai" => Box::new(OpenAiProvider::with_config(key, config).unwrap()),
        "anthropic" => Box::new(AnthropicProvider::with_config(key, config, "2023-06-01").unwrap()),
        "gemini" => Box::new(GeminiProvider::with_config(key, config).unwrap()),
        _ => panic!(),
    }
}
fn request() -> ModelRequest {
    let mut r = ModelRequest::new(
        "test-model",
        vec![
            Message::text(Role::System, "Be useful"),
            Message::text(Role::User, "hello"),
        ],
    );
    r.tools.push(ToolDefinition{name:"echo".into(),description:"Echo text".into(),input_schema:json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]})});
    r
}
fn answer(kind: &str) -> Value {
    match kind {
        "openai" | "bedrock" => {
            json!({"id":"r1","model":"test-model","choices":[{"message":{"role":"assistant","content":"done"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2,"total_tokens":6}})
        }
        "anthropic" => {
            json!({"id":"r1","type":"message","role":"assistant","model":"test-model","content":[{"type":"text","text":"done"}],"stop_reason":"end_turn","usage":{"input_tokens":4,"output_tokens":2}})
        }
        "gemini" => {
            json!({"modelVersion":"test-model","candidates":[{"content":{"role":"model","parts":[{"text":"done"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":4,"candidatesTokenCount":2,"totalTokenCount":6}})
        }
        _ => panic!(),
    }
}
fn calls(kind: &str) -> Value {
    let args = json!({"text":"hello"});
    match kind {
        "openai" | "bedrock" => {
            json!({"model":"test-model","choices":[{"message":{"role":"assistant","content":"working","tool_calls":[{"id":"a","type":"function","function":{"name":"echo","arguments":args.to_string()}},{"id":"b","type":"function","function":{"name":"echo","arguments":args.to_string()}}]},"finish_reason":"tool_calls"}]})
        }
        "anthropic" => {
            json!({"type":"message","role":"assistant","model":"test-model","content":[{"type":"thinking","thinking":"","signature":"opaque-signed"},{"type":"text","text":"working"},{"type":"tool_use","id":"a","name":"echo","input":args},{"type":"tool_use","id":"b","name":"echo","input":args}],"stop_reason":"tool_use"})
        }
        "gemini" => {
            json!({"modelVersion":"test-model","candidates":[{"content":{"role":"model","parts":[{"text":"working"},{"functionCall":{"id":"a","name":"echo","args":args},"thoughtSignature":"opaque-signed"},{"functionCall":{"name":"echo","args":args}}]},"finishReason":"STOP"}]})
        }
        _ => panic!(),
    }
}
fn count_calls(r: &ModelResponse) -> usize {
    r.content
        .iter()
        .filter(|c| matches!(c, ContentBlock::ToolCall { .. }))
        .count()
}
#[test]
fn native_text_and_correlated_multi_call_roundtrips_share_one_contract() {
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        let server = Server::new(vec![(200, calls(kind)), (200, answer(kind))]);
        let p = provider(kind, server.config.clone());
        let mut r = request();
        r.options.max_output_tokens = Some(800);
        r.options.temperature = Some(0.4);
        r.options.top_p = if kind == "anthropic" { None } else { Some(0.8) };
        r.options.stop_sequences = vec!["END".into()];
        r.options.tool_choice = ToolChoice::Named("echo".into());
        let response = p.complete(&r).unwrap();
        assert_eq!(count_calls(&response), 2);
        assert!(response.final_text().is_err());
        assert!(response.usage.is_none());
        r.messages.push(response.assistant_message());
        for block in &response.content {
            if let ContentBlock::ToolCall { id, name, .. } = block {
                r.messages
                    .push(Message::tool_result(id, name, json!({"ok":true})));
            }
        }
        let final_response = p.complete(&r).unwrap();
        assert_eq!(final_response.final_text().unwrap(), "done");
        assert_eq!(final_response.usage.unwrap().input_tokens, Some(4));
        let seen = server.finish();
        assert_eq!(seen.len(), 2);
        assert!(
            !seen[0]
                .head
                .lines()
                .next()
                .unwrap()
                .contains("offline-secret")
        );
        let wire = &seen[0].body;
        match kind {
            "openai" | "bedrock" => {
                assert!(seen[0].head.starts_with("POST /v1/chat/completions "));
                assert!(
                    seen[0]
                        .head
                        .to_lowercase()
                        .contains("authorization: bearer offline-secret")
                );
                assert_eq!(wire["messages"][0]["content"], "Be useful");
                assert_eq!(
                    wire["tools"][0]["function"]["parameters"],
                    r.tools[0].input_schema
                );
                assert_eq!(wire["max_completion_tokens"], 800);
                assert_eq!(wire["tool_choice"]["function"]["name"], "echo");
                assert_eq!(seen[1].body["messages"][3]["tool_call_id"], "a");
                assert_eq!(seen[1].body["messages"][4]["tool_call_id"], "b");
            }
            "anthropic" => {
                assert!(seen[0].head.starts_with("POST /v1/messages "));
                assert!(
                    seen[0]
                        .head
                        .to_lowercase()
                        .contains("x-api-key: offline-secret")
                );
                assert!(
                    seen[0]
                        .head
                        .to_lowercase()
                        .contains("anthropic-version: 2023-06-01")
                );
                assert_eq!(wire["system"][0]["text"], "Be useful");
                assert_eq!(wire["max_tokens"], 800);
                assert_eq!(
                    seen[1].body["messages"][1]["content"][0]["signature"],
                    "opaque-signed"
                );
                assert_eq!(
                    seen[1].body["messages"][2]["content"]
                        .as_array()
                        .unwrap()
                        .len(),
                    2
                );
                assert_eq!(
                    seen[1].body["messages"][2]["content"][1]["tool_use_id"],
                    "b"
                );
            }
            "gemini" => {
                assert!(
                    seen[0]
                        .head
                        .starts_with("POST /v1/models/test-model:generateContent ")
                );
                assert!(
                    seen[0]
                        .head
                        .to_lowercase()
                        .contains("x-goog-api-key: offline-secret")
                );
                assert_eq!(wire["systemInstruction"]["parts"][0]["text"], "Be useful");
                assert_eq!(wire["generationConfig"]["maxOutputTokens"], 800);
                assert_eq!(
                    seen[1].body["contents"][1]["parts"][1]["thoughtSignature"],
                    "opaque-signed"
                );
                assert_eq!(
                    seen[1].body["contents"][2]["parts"][0]["functionResponse"]["id"],
                    "a"
                );
                assert!(
                    seen[1].body["contents"][2]["parts"][1]["functionResponse"]
                        .get("id")
                        .is_none()
                );
            }
            _ => panic!(),
        }
    }
}

#[test]
fn malformed_unsupported_and_unsuccessful_turns_never_become_calls() {
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        let mut variants = vec![json!({})];
        let mut v = calls(kind);
        match kind {
            "openai" | "bedrock" => v["choices"][0]["message"]["tool_calls"][1]["id"] = json!("a"),
            "anthropic" => v["content"][3]["id"] = json!("a"),
            "gemini" => {
                v["candidates"][0]["content"]["parts"][2]["functionCall"]["id"] = json!("a")
            }
            _ => panic!(),
        };
        variants.push(v);
        let mut v = calls(kind);
        match kind {
            "openai" | "bedrock" => {
                v["choices"][0]["message"]["tool_calls"][0]["function"]["arguments"] = json!("[]")
            }
            "anthropic" => v["content"][2]["input"] = json!([]),
            "gemini" => {
                v["candidates"][0]["content"]["parts"][1]["functionCall"]["args"] = json!([])
            }
            _ => panic!(),
        };
        variants.push(v);
        let mut v = calls(kind);
        match kind {
            "openai" | "bedrock" => {
                v["choices"][0]["message"]["tool_calls"][0]["function"]["arguments"] =
                    json!("{broken")
            }
            "anthropic" => v["content"][0] = json!({"type":"server_tool_use","name":"web_search"}),
            "gemini" => {
                v["candidates"][0]["content"]["parts"][0] = json!({"inlineData":{"data":"a"}})
            }
            _ => panic!(),
        };
        variants.push(v);
        let mut v = calls(kind);
        match kind {
            "openai" | "bedrock" => v["choices"][0]["finish_reason"] = json!("length"),
            "anthropic" => v["stop_reason"] = json!("max_tokens"),
            "gemini" => v["candidates"][0]["finishReason"] = json!("MAX_TOKENS"),
            _ => panic!(),
        };
        variants.push(v);
        let mut v = answer(kind);
        match kind {
            "openai" | "bedrock" => v["choices"][0]["message"]["refusal"] = json!("refused"),
            "anthropic" => v["stop_reason"] = json!("refusal"),
            "gemini" => v["promptFeedback"] = json!({"blockReason":"SAFETY"}),
            _ => panic!(),
        };
        variants.push(v);
        let mut v = answer(kind);
        match kind {
            "openai" | "bedrock" => v["choices"][0]["message"]["content"] = json!(""),
            "anthropic" => v["content"] = json!([]),
            "gemini" => v["candidates"][0]["content"]["parts"] = json!([]),
            _ => panic!(),
        };
        variants.push(v);
        if kind != "anthropic" {
            let mut v = answer(kind);
            let key = if matches!(kind, "openai" | "bedrock") {
                "choices"
            } else {
                "candidates"
            };
            let x = v[key][0].clone();
            v[key].as_array_mut().unwrap().push(x);
            variants.push(v);
        }
        for v in variants {
            let server = Server::new(vec![(200, v)]);
            let p = provider(kind, server.config.clone());
            assert!(p.complete(&request()).is_err(), "{kind}");
            assert_eq!(server.finish().len(), 1);
        }
    }
}

#[test]
fn transport_failures_are_safe_bounded_and_not_retried() {
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        for (status, expected) in [
            (400, ProviderErrorKind::InvalidRequest),
            (401, ProviderErrorKind::Authentication),
            (403, ProviderErrorKind::Permission),
            (429, ProviderErrorKind::RateLimit),
            (503, ProviderErrorKind::Server),
            (302, ProviderErrorKind::Transport),
        ] {
            let server = Server::raw(vec![(
                status,
                "offline-secret hello private".into(),
                "Retry-After: 2\r\nLocation: http://127.0.0.1:1/stolen\r\n".into(),
                Duration::ZERO,
            )]);
            let p = provider(kind, server.config.clone());
            let e = p.complete(&request()).unwrap_err();
            assert_eq!(e.kind, expected);
            assert_eq!(e.status, Some(status));
            assert_eq!(e.retry_after_seconds, Some(2));
            let diagnostic = format!("{e:?} {e}");
            assert!(!diagnostic.contains("offline-secret"));
            assert!(!diagnostic.contains("hello"));
            assert!(!diagnostic.contains("http"));
            assert_eq!(server.finish().len(), 1);
        }
        for (body, extra, limit) in [
            ("invalid json".into(), String::new(), 1024),
            ("x".repeat(128), String::new(), 64),
            ("x".repeat(128), "Transfer-Encoding: chunked\r\n".into(), 64),
        ] {
            let server = Server::raw(vec![(200, body, extra, Duration::ZERO)]);
            let mut config = server.config.clone();
            config.max_response_bytes = limit;
            let e = provider(kind, config).complete(&request()).unwrap_err();
            assert_eq!(e.kind, ProviderErrorKind::MalformedResponse);
            assert_eq!(server.finish().len(), 1);
        }
        let server = Server::raw(vec![(
            200,
            answer(kind).to_string(),
            String::new(),
            Duration::from_millis(150),
        )]);
        let mut config = server.config.clone();
        config.timeout = Duration::from_millis(30);
        let e = provider(kind, config).complete(&request()).unwrap_err();
        assert_eq!(e.kind, ProviderErrorKind::Timeout);
        assert_eq!(server.finish().len(), 1);
    }
    assert!(!format!("{:?}", ApiKey::new("offline-secret").unwrap()).contains("offline-secret"));
    for key in ["", "   ", "bad\nkey"] {
        assert!(ApiKey::new(key).is_err());
    }
    for url in [
        "http://example.com/",
        "https://user:secret@example.com/",
        "https://example.com/?key=secret",
        "https://example.com/#secret",
        "not a URL",
    ] {
        assert!(
            OpenAiProvider::with_config(ApiKey::new("k").unwrap(), TransportConfig::new(url))
                .is_err()
        );
    }
    assert!(
        OpenAiProvider::with_config(
            ApiKey::new("k").unwrap(),
            TransportConfig::new("http://127.0.0.1/")
        )
        .is_err()
    );
}

#[test]
fn invalid_extensions_history_options_and_foreign_context_fail_before_http() {
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        let mut config = TransportConfig::new("http://127.0.0.1:1/");
        config.allow_loopback_http = true;
        let p = provider(kind, config);
        let mut variants = vec![];
        let mut r = request();
        r.extensions = json!({kind:{"model":"override"}});
        variants.push(r);
        let mut r = request();
        r.options.max_output_tokens = Some(0);
        variants.push(r);
        let mut r = request();
        r.options.top_p = Some(1.5);
        variants.push(r);
        let mut r = request();
        r.options.temperature = Some(f64::NAN);
        variants.push(r);
        let mut r = request();
        r.messages.push(Message {
            role: Role::Assistant,
            content: vec![ContentBlock::Text { text: "x".into() }],
            continuation: Some(Continuation {
                provider: "foreign".into(),
                data: json!({}),
            }),
        });
        variants.push(r);
        let mut r = request();
        r.messages
            .push(Message::tool_result("missing", "echo", json!({})));
        variants.push(r);
        let mut r = request();
        r.options.reasoning_effort = Some(ReasoningEffort::High);
        variants.push(r);
        for r in variants {
            let e = p.complete(&r).unwrap_err();
            assert!(
                matches!(
                    e.kind,
                    ProviderErrorKind::InvalidRequest | ProviderErrorKind::UnsupportedFeature
                ),
                "{kind}: {e}"
            );
        }
    }
}

#[test]
fn inference_controls_map_to_native_fields_without_cross_provider_approximations() {
    for (kind, model, effort, thinking, pointer, expected) in [
        (
            "openai",
            "o3",
            Some(ReasoningEffort::High),
            None,
            "/reasoning_effort",
            json!("high"),
        ),
        (
            "anthropic",
            "claude-opus-5-5",
            Some(ReasoningEffort::Xhigh),
            Some(Thinking::Adaptive),
            "/output_config/effort",
            json!("xhigh"),
        ),
        (
            "anthropic",
            "claude-sonnet-4-5",
            None,
            Some(Thinking::Budget(2048)),
            "/thinking/budget_tokens",
            json!(2048),
        ),
        (
            "gemini",
            "gemini-3-flash-preview",
            None,
            Some(Thinking::Level(ThinkingLevel::Minimal)),
            "/generationConfig/thinkingConfig/thinkingLevel",
            json!("MINIMAL"),
        ),
        (
            "gemini",
            "gemini-2.5-pro",
            None,
            Some(Thinking::Budget(2048)),
            "/generationConfig/thinkingConfig/thinkingBudget",
            json!(2048),
        ),
        (
            "gemini",
            "gemini-2.5-flash",
            None,
            Some(Thinking::Disabled),
            "/generationConfig/thinkingConfig/thinkingBudget",
            json!(0),
        ),
    ] {
        let server = Server::new(vec![(200, answer(kind))]);
        let p = provider(kind, server.config.clone());
        let mut r = request();
        r.model = model.into();
        r.options.reasoning_effort = effort;
        r.options.thinking = thinking;
        assert_ne!(
            p.reasoning_capabilities(model),
            ReasoningCapabilities::default()
        );
        p.complete(&r).unwrap();
        let seen = server.finish();
        assert_eq!(seen[0].body.pointer(pointer), Some(&expected));
        if kind == "anthropic" && thinking == Some(Thinking::Adaptive) {
            assert_eq!(seen[0].body["thinking"]["type"], "adaptive");
            assert_eq!(seen[0].body["thinking"]["display"], "omitted");
        }
    }
    for (kind, model, thinking, effort) in [
        ("openai", "o3", Some(Thinking::Budget(2000)), None),
        ("openai", "o3", None, Some(ReasoningEffort::Max)),
        (
            "anthropic",
            "claude-opus-5-5",
            Some(Thinking::Disabled),
            None,
        ),
        (
            "anthropic",
            "claude-sonnet-4-5",
            Some(Thinking::Budget(4096)),
            None,
        ),
        (
            "anthropic",
            "claude-opus-4-6",
            Some(Thinking::Budget(2)),
            None,
        ),
        (
            "gemini",
            "gemini-3-pro-preview",
            Some(Thinking::Level(ThinkingLevel::Medium)),
            None,
        ),
        ("gemini", "gemini-2.5-pro", Some(Thinking::Disabled), None),
        (
            "gemini",
            "gemini-2.5-flash",
            None,
            Some(ReasoningEffort::High),
        ),
    ] {
        let mut config = TransportConfig::new("http://127.0.0.1:1/");
        config.allow_loopback_http = true;
        let p = provider(kind, config);
        let mut r = request();
        r.model = model.into();
        r.options.thinking = thinking;
        r.options.reasoning_effort = effort;
        assert!(matches!(
            p.complete(&r).unwrap_err().kind,
            ProviderErrorKind::InvalidRequest | ProviderErrorKind::UnsupportedFeature
        ));
    }
    for (kind, model) in [("openai", "o3"), ("anthropic", "claude-opus-5-5")] {
        let mut config = TransportConfig::new("http://127.0.0.1:1/");
        config.allow_loopback_http = true;
        let p = provider(kind, config);
        let mut r = request();
        r.model = model.into();
        r.options.temperature = Some(0.5);
        assert_eq!(
            p.complete(&r).unwrap_err().kind,
            ProviderErrorKind::UnsupportedFeature
        );
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoInput {
    text: String,
}
#[test]
fn registered_agents_use_each_native_adapter_without_vendor_branches() {
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        let server = Server::new(vec![(200, calls(kind)), (200, answer(kind))]);
        let p = provider(kind, server.config.clone());
        let invoked = AtomicUsize::new(0);
        let tool = TypedTool::new(request().tools.remove(0), |input: EchoInput| {
            invoked.fetch_add(1, Ordering::SeqCst);
            Ok(input.text)
        });
        let mut app =
            agent360_application::Application::new(agent360_storage::MemoryRunStore::default());
        app.register_agent(
            "test",
            agent360_application::Agent::new("test", "Be useful", "test-model"),
            p.as_ref(),
            vec![&tool],
        )
        .unwrap();
        assert_eq!(app.invoke("test", "hello").unwrap(), "done");
        assert_eq!(invoked.load(Ordering::SeqCst), 2);
        assert_eq!(server.finish().len(), 2);
    }
}

struct Scripted {
    responses: Mutex<std::collections::VecDeque<ModelResponse>>,
    seen: Mutex<Vec<ModelRequest>>,
}
impl ModelProvider for Scripted {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        self.seen.lock().unwrap().push(r.clone());
        Ok(self.responses.lock().unwrap().pop_front().unwrap())
    }
}
fn batch() -> ModelResponse {
    let mut response = ModelResponse::tool_call("fixture", "a", "echo", json!({"text":"first"}));
    response.content.push(ContentBlock::ToolCall {
        id: "b".into(),
        name: "echo".into(),
        arguments: json!({"text":"second"}),
    });
    response
}
#[test]
fn batch_validation_precedes_effects_and_runtime_failure_stops_later_calls() {
    use agent360_application::{Agent, execute_report};
    for mode in ["malformed", "unknown", "duplicate"] {
        let mut response = batch();
        if let ContentBlock::ToolCall {
            id,
            name,
            arguments,
        } = &mut response.content[1]
        {
            match mode {
                "malformed" => *arguments = json!({"text":42}),
                "unknown" => *name = "missing".into(),
                "duplicate" => *id = "a".into(),
                _ => unreachable!(),
            }
        }
        let p = Scripted {
            responses: Mutex::new([response].into()),
            seen: Mutex::new(vec![]),
        };
        let effects = AtomicUsize::new(0);
        let tool = TypedTool::new(request().tools.remove(0), |i: EchoInput| {
            effects.fetch_add(1, Ordering::SeqCst);
            Ok(i.text)
        });
        let report = execute_report(
            &Agent::new("test", "hi", "fixture"),
            &p,
            &[&tool],
            "hi",
            None,
        );
        assert!(report.result.is_err());
        assert_eq!(effects.load(Ordering::SeqCst), 0);
        assert!(report.tools.is_empty());
    }
    let mut response = batch();
    response.content.push(ContentBlock::ToolCall {
        id: "c".into(),
        name: "echo".into(),
        arguments: json!({"text":"third"}),
    });
    let p = Scripted {
        responses: Mutex::new([response].into()),
        seen: Mutex::new(vec![]),
    };
    let effects = AtomicUsize::new(0);
    let tool = TypedTool::new(request().tools.remove(0), |i: EchoInput| {
        effects.fetch_add(1, Ordering::SeqCst);
        if i.text == "second" {
            Err(Error("failed effect".into()))
        } else {
            Ok(i.text)
        }
    });
    let report = execute_report(
        &Agent::new("test", "hi", "fixture"),
        &p,
        &[&tool],
        "hi",
        None,
    );
    assert!(report.result.is_err());
    assert_eq!(effects.load(Ordering::SeqCst), 2);
    assert_eq!(report.tools.len(), 2);
    assert_eq!(report.tools[0].call_id, "a");
    assert_eq!(report.tools[1].call_id, "b");
    assert!(report.tools[0].result.is_some());
    assert!(report.tools[1].error.is_some());
}

#[test]
fn batch_is_one_model_call_and_agent_options_reach_the_shared_request() {
    use agent360_application::{Agent, execute_report};
    let p = Scripted {
        responses: Mutex::new([batch()].into()),
        seen: Mutex::new(vec![]),
    };
    let tool = TypedTool::new(request().tools.remove(0), |i: EchoInput| Ok(i.text));
    let mut agent = Agent::new("test", "hi", "fixture").with_model_options(GenerationOptions {
        reasoning_effort: Some(ReasoningEffort::High),
        ..Default::default()
    });
    agent.max_model_calls = 1;
    let report = execute_report(&agent, &p, &[&tool], "hi", None);
    assert!(
        report
            .result
            .unwrap_err()
            .to_string()
            .contains("model call limit")
    );
    assert_eq!(report.tools.len(), 2);
    let seen = p.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].options.reasoning_effort,
        Some(ReasoningEffort::High)
    );
}

#[test]
fn echo_fixture_keeps_credentials_optional_and_uses_the_same_trait() {
    let p: &dyn ModelProvider = &EchoProvider;
    let mut r = request();
    r.model = "fixture/echo".into();
    let response = p.complete(&r).unwrap();
    r.messages.push(response.assistant_message());
    r.messages
        .push(Message::tool_result("call-1", "echo", json!("hello")));
    assert_eq!(
        p.complete(&r).unwrap().final_text().unwrap(),
        "Echo tool returned: \"hello\""
    );
    r.options.thinking = Some(Thinking::Adaptive);
    assert_eq!(
        p.complete(&r).unwrap_err().kind,
        ProviderErrorKind::UnsupportedFeature
    );
}

#[test]
fn direct_model_tasks_preserve_the_normalized_envelope_for_all_adapters() {
    use agent360_core::StepHost;
    for kind in ["openai", "anthropic", "gemini", "bedrock"] {
        let server = Server::new(vec![(200, answer(kind))]);
        let p = provider(kind, server.config.clone());
        let mut app =
            agent360_application::Application::new(agent360_storage::MemoryRunStore::default());
        app.register_provider("model", Arc::from(p)).unwrap();
        let v = app
            .call(
                &ComponentCall::Model {
                    provider: "model".into(),
                    model: "test-model".into(),
                },
                json!("hello"),
                &Invocation::default(),
            )
            .unwrap();
        let TaskOutcome::Completed(v) = v else {
            panic!("model task unexpectedly awaiting")
        };
        assert_eq!(v["model"], "test-model");
        assert_eq!(v["content"][0], json!({"type":"text","text":"done"}));
        assert_eq!(v["finish_reason"], "stop");
        assert_eq!(v["usage"]["input_tokens"], 4);
        assert!(v.get("response_id").is_some());
        assert_eq!(server.finish().len(), 1);
    }
}

#[test]
fn required_thinking_context_is_opaque_and_excluded_from_final_text() {
    for kind in ["anthropic", "gemini"] {
        let mut v = answer(kind);
        if kind == "anthropic" {
            v["content"].as_array_mut().unwrap().insert(
                0,
                json!({"type":"thinking","thinking":"hidden-fixture","signature":"signed-fixture"}),
            );
        } else {
            v["candidates"][0]["content"]["parts"].as_array_mut().unwrap().insert(0,json!({"text":"hidden-fixture","thought":true,"thoughtSignature":"signed-fixture"}));
        }
        let server = Server::new(vec![(200, v)]);
        let p = provider(kind, server.config.clone());
        let response = p.complete(&request()).unwrap();
        assert_eq!(response.final_text().unwrap(), "done");
        assert!(!format!("{response:?}").contains("hidden-fixture"));
        assert!(response.continuation.is_some());
        assert_eq!(server.finish().len(), 1);
    }
}

#[derive(Default)]
struct ProgressCapture(Mutex<Vec<AgentProgress>>);
impl ProgressSink for ProgressCapture {
    fn emit(&self, event: AgentProgress) {
        self.0.lock().unwrap().push(event)
    }
}
#[test]
fn main_loop_progress_is_ordered_and_excludes_model_and_tool_payloads() {
    let p = Scripted {
        responses: Mutex::new(
            [
                batch(),
                ModelResponse::text("fixture", "private final answer"),
            ]
            .into(),
        ),
        seen: Mutex::new(vec![]),
    };
    let tool = TypedTool::new(request().tools.remove(0), |i: EchoInput| Ok(i.text));
    let sink = Arc::new(ProgressCapture::default());
    let invocation = Invocation {
        progress: Some(sink.clone()),
        agent_loops: Some(Default::default()),
        ..Default::default()
    };
    let report = agent360_application::execute_report_with_context(
        &agent360_application::Agent::new("main", "secret instructions", "fixture"),
        &p,
        &[&tool],
        "private prompt",
        &invocation,
    );
    assert_eq!(report.result.unwrap(), "private final answer");
    let records = invocation.take_agent_loops();
    assert_eq!(records.len(), 1);
    let turns = &records[0].iterations;
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].tools.len(), 2);
    assert!(turns[0].tools.iter().all(|tool| tool.succeeded));
    assert!(turns[1].tools.is_empty());
    let metadata = serde_json::to_string(&records).unwrap();
    assert!(!metadata.contains("private"));
    assert!(!metadata.contains("secret instructions"));
    assert!(!metadata.contains("first") && !metadata.contains("second"));
    let events = sink.0.lock().unwrap();
    assert_eq!(
        events.iter().map(|e| e.phase).collect::<Vec<_>>(),
        vec![
            AgentPhase::Started,
            AgentPhase::ModelStarted,
            AgentPhase::ToolStarted,
            AgentPhase::ToolSucceeded,
            AgentPhase::ToolStarted,
            AgentPhase::ToolSucceeded,
            AgentPhase::PreparingResponse,
            AgentPhase::Completed
        ]
    );
    let serialized = serde_json::to_string(&*events).unwrap();
    for hidden in [
        "private prompt",
        "private final answer",
        "secret instructions",
        "first",
        "second",
    ] {
        assert!(!serialized.contains(hidden));
    }
    assert!(
        !serde_json::to_string(&invocation)
            .unwrap()
            .contains("progress")
    );
}
#[test]
fn tool_failure_emits_generic_terminal_status_without_the_raw_error() {
    let p = Scripted {
        responses: Mutex::new([batch()].into()),
        seen: Mutex::new(vec![]),
    };
    let tool = TypedTool::new(
        request().tools.remove(0),
        |_: EchoInput| -> Result<String> { Err(Error("private tool error".into())) },
    );
    let sink = Arc::new(ProgressCapture::default());
    let invocation = Invocation {
        progress: Some(sink.clone()),
        ..Default::default()
    };
    let report = agent360_application::execute_report_with_context(
        &agent360_application::Agent::new("main", "hi", "fixture"),
        &p,
        &[&tool],
        "hi",
        &invocation,
    );
    assert!(report.result.is_err());
    let events = sink.0.lock().unwrap();
    assert_eq!(
        events.iter().map(|e| e.phase).collect::<Vec<_>>(),
        vec![
            AgentPhase::Started,
            AgentPhase::ModelStarted,
            AgentPhase::ToolStarted,
            AgentPhase::ToolFailed,
            AgentPhase::Failed
        ]
    );
    assert!(
        !serde_json::to_string(&*events)
            .unwrap()
            .contains("private tool error")
    );
}

#[test]
fn cancelled_tool_batch_retains_first_exchange_and_skips_later_calls() {
    use agent360_core::{ExecutionControl, Invocation, Tool, ToolDefinition};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Batch;
    impl ModelProvider for Batch {
        fn complete(&self, _: &ModelRequest) -> agent360_core::ModelResult<ModelResponse> {
            let mut r = ModelResponse::tool_call("fixture", "first", "work", json!({}));
            r.content.push(agent360_core::ContentBlock::ToolCall {
                id: "second".into(),
                name: "work".into(),
                arguments: json!({}),
            });
            Ok(r)
        }
    }
    struct Work(ExecutionControl, Arc<AtomicUsize>);
    impl Tool for Work {
        fn definition(&self) -> ToolDefinition {
            ToolDefinition {
                name: "work".into(),
                description: "work".into(),
                input_schema: json!({"type":"object"}),
            }
        }
        fn validate_input(&self, _: &Value) -> agent360_core::Result<()> {
            Ok(())
        }
        fn invoke(&self, _: Value) -> agent360_core::Result<Value> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.cancel();
            Ok(json!("effect completed"))
        }
    }
    let control = ExecutionControl::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let tool = Work(control.clone(), calls.clone());
    let report = agent360_application::execute_report_with_context(
        &agent360_application::Agent::new("agent", "instructions", "fixture"),
        &Batch,
        &[&tool],
        "input",
        &Invocation {
            control: Some(control),
            ..Invocation::default()
        },
    );
    assert_eq!(
        agent360_core::StopReason::from_error(&report.result.unwrap_err()),
        Some(agent360_core::StopReason::Cancelled)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(report.tools.len(), 1);
    assert_eq!(report.tools[0].result, Some(json!("effect completed")));
}

#[test]
fn custom_chat_endpoint_preserves_identity_and_tool_history() {
    let server = Server::new(vec![
        (200, calls("openai")),
        (200, answer("openai")),
        (401, json!({"error":"offline-secret"})),
    ]);
    let mut config = server.config.clone();
    config.base_url.push_str("gateway");
    let p = OpenAiProvider::compatible(
        "team-gateway",
        ApiKey::new("offline-secret").unwrap(),
        config,
    )
    .unwrap();
    assert_eq!(p.descriptor().id, "team-gateway");
    assert!(!p.descriptor().options.contains(&"reasoning_effort"));
    let mut r = request();
    r.model = "vendor/model".into();
    r.options.reasoning_effort = Some(ReasoningEffort::High);
    assert_eq!(
        p.complete(&r).unwrap_err().kind,
        ProviderErrorKind::UnsupportedFeature
    );
    r.options.reasoning_effort = None;
    let response = p.complete(&r).unwrap();
    assert_eq!(count_calls(&response), 2);
    r.messages.push(response.assistant_message());
    for id in ["a", "b"] {
        r.messages
            .push(Message::tool_result(id, "echo", json!({"ok":true})));
    }
    assert_eq!(p.complete(&r).unwrap().final_text().unwrap(), "done");
    let e = p.complete(&r).unwrap_err();
    assert_eq!(e.provider, "team-gateway");
    assert_eq!(e.status, Some(401));
    assert!(!format!("{e:?}").contains("offline-secret"));
    let seen = server.finish();
    assert_eq!(seen.len(), 3);
    assert!(
        seen[0]
            .head
            .starts_with("POST /v1/gateway/chat/completions ")
    );
    assert!(
        seen[0]
            .head
            .to_lowercase()
            .contains("authorization: bearer offline-secret")
    );
    assert_eq!(seen[0].body["model"], "vendor/model");
    assert!(seen[0].body.get("n").is_none());
    assert_eq!(seen[1].body["messages"][4]["tool_call_id"], "b");
}

#[test]
fn bedrock_and_custom_endpoint_validation() {
    let key = || ApiKey::new("offline-secret").unwrap();
    assert_eq!(
        BedrockProvider::new("us-east-1", key())
            .unwrap()
            .descriptor()
            .id,
        "bedrock"
    );
    for region in [
        "",
        "us-east-1.evil/path",
        "user@host",
        "us-east-1?query",
        "-",
        "us-east-1:80",
    ] {
        assert!(BedrockProvider::new(region, key()).is_err());
    }
    for id in [
        "",
        "openai",
        "anthropic",
        "gemini",
        "bedrock",
        "echo",
        "bad id",
    ] {
        assert!(
            OpenAiProvider::compatible(id, key(), TransportConfig::new("https://example.test/v1"))
                .is_err()
        );
    }
    assert!(
        OpenAiProvider::compatible(
            "team",
            key(),
            TransportConfig::new("http://example.test/v1")
        )
        .is_err()
    );
}

#[test]
fn callback_registers_with_the_application_and_validates_both_directions() {
    let descriptor = ProviderDescriptor {
        id: "internal",
        ..Default::default()
    };
    let calls = AtomicUsize::new(0);
    let p = provider_fn(descriptor.clone(), |r| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(ModelResponse::text(&r.model, "hello from custom"))
    })
    .unwrap();
    let mut app =
        agent360_application::Application::new(agent360_storage::MemoryRunStore::default());
    app.register_agent(
        "custom",
        agent360_application::Agent::new("custom", "Be useful", "internal-v1"),
        &p,
        vec![],
    )
    .unwrap();
    assert_eq!(app.invoke("custom", "hello").unwrap(), "hello from custom");
    let mut r = request();
    assert_eq!(
        p.complete(&r).unwrap_err().kind,
        ProviderErrorKind::UnsupportedFeature
    );
    r.tools.clear();
    r.options.temperature = Some(0.5);
    assert_eq!(p.complete(&r).unwrap_err().parameter, Some("temperature"));
    r.options = Default::default();
    let invalid = provider_fn(descriptor, |_| Ok(ModelResponse::text("", "bad"))).unwrap();
    assert_eq!(
        invalid.complete(&r).unwrap_err().kind,
        ProviderErrorKind::MalformedResponse
    );
    let control = ExecutionControl::default();
    control.cancel();
    r.control = Some(control);
    let err = p.complete(&r).unwrap_err();
    assert_eq!(err.kind, ProviderErrorKind::Cancelled);
    assert_eq!(err.provider, "internal");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn bedrock_runtime_uses_bearer_chat_completions_and_preserves_model_ids() {
    let server = Server::new(vec![(200, answer("openai")), (200, json!({"choices":[]}))]);
    let mut config = server.config.clone();
    config.base_url = config.base_url.replace("/v1/", "/openai/v1/");
    let p = BedrockProvider::with_config(ApiKey::new("offline-secret").unwrap(), config).unwrap();
    let r = ModelRequest::new(
        "openai.gpt-oss-120b-1:0",
        vec![Message::text(Role::User, "hello")],
    );
    assert_eq!(p.complete(&r).unwrap().final_text().unwrap(), "done");
    let error = p.complete(&r).unwrap_err();
    assert_eq!(error.kind, ProviderErrorKind::MalformedResponse);
    assert_eq!(error.provider, "bedrock");
    let seen = server.finish();
    assert!(
        seen[0]
            .head
            .starts_with("POST /openai/v1/chat/completions ")
    );
    assert!(
        seen[0]
            .head
            .to_lowercase()
            .contains("authorization: bearer offline-secret")
    );
    assert_eq!(seen[0].body["model"], r.model);
    assert!(seen[0].body.get("n").is_none());
}

#[test]
fn callback_rejects_empty_and_reserved_provider_ids() {
    for id in ["", "echo", "openai", "anthropic", "gemini", "bedrock"] {
        let result = provider_fn(
            ProviderDescriptor {
                id,
                ..Default::default()
            },
            |_| panic!("registration must not call the client"),
        );
        assert_eq!(
            result.err().unwrap().kind,
            ProviderErrorKind::InvalidConfiguration,
            "{id}"
        );
    }
}

#[test]
fn text_only_callback_cannot_return_tool_calls() {
    let provider = provider_fn(ProviderDescriptor::default(), |r| {
        Ok(ModelResponse::tool_call(
            &r.model,
            "call-1",
            "echo",
            json!({"text":"hello"}),
        ))
    })
    .unwrap();
    let request = ModelRequest::new("test-model", vec![Message::text(Role::User, "hello")]);
    assert_eq!(
        provider.complete(&request).unwrap_err().kind,
        ProviderErrorKind::UnsupportedFeature
    );
}

#[test]
fn callback_discards_result_when_deadline_expires_during_execution() {
    let invoked = AtomicUsize::new(0);
    let provider = provider_fn(ProviderDescriptor::default(), |r| {
        invoked.fetch_add(1, Ordering::SeqCst);
        let control = r.control.as_ref().unwrap();
        let start = Instant::now();
        while control.check().is_ok() {
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(5));
        }
        Ok(ModelResponse::text(&r.model, "late result"))
    })
    .unwrap();
    let mut request = ModelRequest::new("test-model", vec![Message::text(Role::User, "hello")]);
    request.control = Some(ExecutionControl::new(Some(unix_time_ms() + 100)));
    assert_eq!(
        provider.complete(&request).unwrap_err().kind,
        ProviderErrorKind::DeadlineExceeded
    );
    assert_eq!(invoked.load(Ordering::SeqCst), 1);
}

#[test]
fn gemini_parse_diagnostics_keep_correlation_and_exclude_payloads() {
    use telemetry::*;
    #[derive(Default)]
    struct Capture(Mutex<Vec<Signal>>);
    impl TelemetrySink for Capture {
        fn record(&self, signal: Signal) {
            self.0.lock().unwrap().push(signal)
        }
    }
    let sink = Arc::new(Capture::default());
    assert!(install(sink.clone()).is_ok());
    for (finish, reason) in [
        ("STOP", None),
        ("OTHER", Some(Reason::GeminiFinishOther)),
        (
            "MALFORMED_FUNCTION_CALL",
            Some(Reason::GeminiMalformedFunctionCall),
        ),
        (
            "UNEXPECTED_TOOL_CALL",
            Some(Reason::GeminiUnexpectedToolCall),
        ),
    ] {
        let mut body = answer("gemini");
        body["candidates"][0]["finishReason"] = json!(finish);
        body["candidates"][0]["content"]["parts"][0]["text"] = json!("private-payload");
        let server = Server::new(vec![(200, body)]);
        let ctx = TraceContext::fresh();
        let _guard = ctx.enter();
        let result = provider("gemini", server.config.clone()).complete(&request());
        assert_eq!(result.is_ok(), reason.is_none());
        if finish == "MALFORMED_FUNCTION_CALL" {
            assert_eq!(
                result.as_ref().unwrap_err().detail,
                Some("malformed_function_call")
            );
        }
        let signals = sink.0.lock().unwrap();
        let matching: Vec<_> = signals
            .iter()
            .filter(|s| s.context.trace_id == ctx.trace_id)
            .collect();
        assert!(
            matching
                .iter()
                .any(|s| s.operation == PROVIDER_HTTP && s.outcome == SUCCESS)
        );
        assert!(matching.iter().any(|s| s.operation == PROVIDER_PARSE
            && s.reason == reason
            && s.parent_span_id.as_ref() == Some(&ctx.span_id)));
        let encoded = serde_json::to_string(&matching).unwrap();
        assert!(!encoded.contains("private-payload") && !encoded.contains("offline-secret"));
    }
}

const PROFILES: [(&str, &str); 4] = [
    ("openai", "o3"),
    ("anthropic", "claude-sonnet-4-5"),
    ("gemini", "gemini-2.5-flash"),
    ("bedrock", "openai.gpt-oss-120b-1:0"),
];

#[test]
fn negotiated_text_and_tool_roundtrips() {
    use ModelOperation::*;
    for (kind, model) in PROFILES.into_iter().chain([("echo", "fixture/echo")]) {
        let server = (kind != "echo").then(|| {
            let mut responses = vec![(200, calls(kind)), (200, answer(kind))];
            for (_, body) in &mut responses {
                body[if kind == "gemini" {
                    "modelVersion"
                } else {
                    "model"
                }] = json!(model);
            }
            Server::new(responses)
        });
        let adapter: Box<dyn ModelProvider> = match &server {
            Some(s) => provider(kind, s.config.clone()),
            None => Box::new(EchoProvider),
        };
        let mut r = request();
        r.model = model.into();
        r.options.required_operations = vec![Text, ToolCalls];
        let caps = adapter.capabilities(model);
        for op in [Text, ToolCalls] {
            let ModelSupport::Tested(e) = caps.support(op) else {
                panic!("missing evidence for {kind}")
            };
            assert_eq!(e.environment, EvidenceEnvironment::Offline);
            assert_eq!(e.version, env!("CARGO_PKG_VERSION"));
            assert_eq!(e.operation, op);
        }
        assert_eq!(caps.reasoning, adapter.reasoning_capabilities(model));
        let first = adapter.complete_checked(&r).unwrap();
        assert!(count_calls(&first) > 0);
        r.messages.push(first.assistant_message());
        for block in first.content {
            if let ContentBlock::ToolCall { id, name, .. } = block {
                r.messages
                    .push(Message::tool_result(id, name, json!("done")));
            }
        }
        assert!(
            adapter
                .complete_checked(&r)
                .unwrap()
                .final_text()
                .unwrap()
                .contains("done")
        );
        if let Some(server) = server {
            let seen = server.finish();
            assert_eq!(seen.len(), 2);
            for wire in seen {
                assert!(!wire.body.to_string().contains("required_operations"));
                assert!(wire.head.contains(model) || wire.body["model"] == model);
            }
        }
    }
}

#[test]
fn required_operations_fail_closed_before_transport() {
    use ModelOperation::*;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut config = TransportConfig::new(format!("http://{}/", listener.local_addr().unwrap()));
    config.allow_loopback_http = true;
    config.timeout = Duration::from_millis(100);
    for (kind, model) in PROFILES {
        let adapter = provider(kind, config.clone());
        let mut r = request();
        r.model = model.into();
        for (op, parameter) in [
            (ImageInput, "image_input"),
            (Streaming, "streaming"),
            (StructuredOutput, "structured_output"),
        ] {
            r.options.required_operations = vec![op];
            let error = adapter.complete(&r).unwrap_err();
            assert_eq!(error.kind, ProviderErrorKind::UnsupportedFeature);
            assert_eq!(error.parameter, Some(parameter));
        }
        r.model = "unverified-profile".into();
        for op in [Text, ToolCalls] {
            r.options.required_operations = vec![op];
            assert_eq!(
                adapter.complete(&r).unwrap_err().detail,
                Some("unverified operation")
            );
        }
        let mut caps = adapter.capabilities(model);
        caps.version = "future";
        assert_eq!(caps.support(Text), ModelSupport::Unknown);
        assert!(caps.require(&[Text]).is_err());
        caps = adapter.capabilities(model);
        caps.model = "different-model".into();
        assert!(caps.require(&[Text]).is_err());
        caps = adapter.capabilities(model);
        caps.streaming = caps.tool_calls;
        assert!(caps.require(&[Streaming]).is_err());
        caps.tool_calls = ModelSupport::Preview;
        assert!(caps.require(&[ToolCalls]).is_err());
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn explicit_requirements_block_unverified_legacy_clients() {
    let calls = AtomicUsize::new(0);
    let p = provider_fn(
        ProviderDescriptor {
            id: "chat-only",
            ..Default::default()
        },
        |r| {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok(ModelResponse::text(&r.model, "ok"))
        },
    )
    .unwrap();
    let mut r = ModelRequest::new("chat", vec![Message::text(Role::User, "hello")]);
    r.options
        .required_operations
        .push(ModelOperation::ImageInput);
    assert_eq!(
        p.complete(&r).unwrap_err().kind,
        ProviderErrorKind::UnsupportedFeature
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    r.options.required_operations.clear();
    assert!(p.complete(&r).is_ok());
}

#[test]
fn gemini_typed_output() {
    let model = "gemini-3.5-flash-lite";
    let server = Server::new(vec![(
        200,
        json!({"modelVersion":model,"candidates":[{"content":{"role":"model","parts":[{"text":"{\"ok\":true}"}]},"finishReason":"STOP"}]}),
    )]);
    let adapter = provider("gemini", server.config.clone());
    let mut r = ModelRequest::new(model, vec![Message::text(Role::User, "ok?")]);
    r.options
        .required_operations
        .push(ModelOperation::StructuredOutput);
    r.extensions =
        json!({"output_schema":{"type":"object","properties":{"ok":{"type":"boolean"}}}});
    assert_eq!(
        adapter.complete_checked(&r).unwrap().final_text().unwrap(),
        "{\"ok\":true}"
    );
    let seen = server.finish();
    assert_eq!(
        seen[0].body["generationConfig"]["responseMimeType"],
        "application/json"
    );
    assert_eq!(
        seen[0].body["generationConfig"]["responseJsonSchema"],
        r.extensions["output_schema"]
    );
}
