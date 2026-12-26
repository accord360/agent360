use agent360_core::*;
use serde_json::json;

#[test]
fn complete_turn_and_inference_options_roundtrip_without_inventing_usage() {
    let mut response = ModelResponse::tool_call("model", "c1", "lookup", json!({"id":1}));
    response.content.insert(
        0,
        ContentBlock::Text {
            text: "working".into(),
        },
    );
    response.continuation = Some(Continuation {
        provider: "test".into(),
        data: json!({"signature":"private"}),
    });
    response.validate("test").unwrap();
    let restored: ModelResponse =
        serde_json::from_value(serde_json::to_value(&response).unwrap()).unwrap();
    assert_eq!(restored, response);
    assert!(restored.usage.is_none());
    assert!(restored.final_text().is_err());
    assert!(!format!("{restored:?}").contains("private"));
    let mut request = ModelRequest::new(
        "model",
        vec![
            Message::text(Role::User, "hi"),
            restored.assistant_message(),
            Message::tool_result("c1", "lookup", json!({"found":true})),
        ],
    );
    request.options = GenerationOptions {
        max_output_tokens: Some(4096),
        reasoning_effort: Some(ReasoningEffort::High),
        thinking: Some(Thinking::Budget(2048)),
        ..Default::default()
    };
    let restored: ModelRequest =
        serde_json::from_value(serde_json::to_value(&request).unwrap()).unwrap();
    assert_eq!(restored.options, request.options);
    assert_eq!(restored.messages, request.messages);
    restored.validate("test").unwrap();
    assert!(request.validate("other").is_err());
}

#[test]
fn history_rejects_unmatched_results_and_unresolved_or_reused_calls() {
    let call = ModelResponse::tool_call("model", "c1", "lookup", json!({})).assistant_message();
    let mut r = ModelRequest::new("model", vec![Message::text(Role::User, "hi"), call.clone()]);
    assert!(r.validate("test").is_err());
    r.messages
        .push(Message::tool_result("wrong", "lookup", json!({})));
    assert!(r.validate("test").is_err());
    r.messages.pop();
    r.messages
        .push(Message::tool_result("c1", "lookup", json!({})));
    r.validate("test").unwrap();
    r.messages.push(call);
    assert!(r.validate("test").is_err());
}

#[test]
fn invalid_options_and_completion_reasons_are_checked() {
    assert!(
        serde_json::from_value::<GenerationOptions>(json!({"reasoning_effort_override":"high"}))
            .is_err()
    );
    let mut r = ModelRequest::new("model", vec![Message::text(Role::User, "hi")]);
    r.options.max_output_tokens = Some(0);
    assert!(r.validate("test").is_err());
    r.options.max_output_tokens = None;
    r.options.top_p = Some(0.0);
    assert!(r.validate("test").is_err());
    r.options.top_p = None;
    r.options.temperature = Some(f64::INFINITY);
    assert!(r.validate("test").is_err());
    for finish in [
        FinishReason::Length,
        FinishReason::Refused,
        FinishReason::Other,
    ] {
        let mut response = ModelResponse::text("model", "apparently usable");
        response.finish_reason = finish;
        assert!(response.final_text().is_err());
    }
    let mut response = ModelResponse::tool_call("model", "c", "echo", json!({}));
    response.content.push(response.content[0].clone());
    assert!(response.validate("test").is_err());
}

#[test]
fn profile_evidence_needs_direction_transport_and_exact_scope() {
    use ModelOperation::*;
    let mut c = ModelCapabilities::declared(ProviderDescriptor::default(), "v1", "fixture");
    let e = ModelEvidence {
        adapter: "custom",
        version: "v1",
        model: "fixture",
        operation: ImageInput,
        suite: "contract",
        environment: EvidenceEnvironment::Offline,
        passed: true,
    };
    c.image_input = ModelSupport::Tested(e);
    let mut n = ModelNeeds {
        cost: Some(Preference::Low),
        latency: Some(Preference::Balanced),
        ..Default::default()
    };
    assert_eq!(n.validate(&c, false), Ok(EvidenceScope::Ordinary));
    for (media, input, output) in [
        (
            Media::Image,
            "image_input_transport",
            "image_output_transport",
        ),
        (
            Media::Audio,
            "audio_input_transport",
            "audio_output_transport",
        ),
        (
            Media::Video,
            "video_input_transport",
            "video_output_transport",
        ),
    ] {
        n.input = vec![media];
        assert_eq!(n.validate(&c, false), Err(input));
        n.input.clear();
        n.output = vec![media];
        assert_eq!(n.validate(&c, false), Err(output));
    }
    n.output = vec![Media::Text];
    let ok = ModelEvidence {
        operation: Text,
        ..e
    };
    for bad in [
        e,
        ModelEvidence {
            version: "v2",
            ..ok
        },
        ModelEvidence {
            adapter: "foreign",
            ..ok
        },
        ModelEvidence {
            model: "other",
            ..ok
        },
        ModelEvidence { suite: " ", ..ok },
        ModelEvidence {
            passed: false,
            ..ok
        },
    ] {
        c.text = ModelSupport::Tested(bad);
        assert_eq!(n.validate(&c, false), Err("text"));
    }
    for status in [
        ModelSupport::Unknown,
        ModelSupport::Preview,
        ModelSupport::Declared,
        ModelSupport::Unsupported,
    ] {
        c.text = status;
        assert!(n.validate(&c, false).is_err());
    }
    c.text = ModelSupport::Tested(ok);
    assert_eq!(n.validate(&c, false), Ok(EvidenceScope::Offline));
    n.live = true;
    assert_eq!(n.validate(&c, false), Err("text"));
    c.text = ModelSupport::Tested(ModelEvidence {
        environment: EvidenceEnvironment::Live,
        ..ok
    });
    assert_eq!(n.validate(&c, false), Ok(EvidenceScope::Live));
    n.operations.push(Streaming);
    assert_eq!(n.validate(&c, false), Err("streaming_transport"));
}
