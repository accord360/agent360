//! Adapt a synchronous client without defining a new trait implementation.
use agent360_core::*;

pub(crate) fn check_id(id: &str) -> ModelResult<()> {
    if id.is_empty()
        || matches!(id, "openai" | "anthropic" | "gemini" | "bedrock" | "echo")
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(ProviderError::new(
            "configuration",
            ProviderErrorKind::InvalidConfiguration,
        ));
    }
    Ok(())
}

/// Wrap a client callback in the standard request, response and cancellation checks.
/// The callback translates options, handles in-flight cancellation and sanitizes client errors.
/// Use a distinct stable ID for each protocol so continuation data cannot cross adapters.
///
/// ```
/// use agent360_providers::*;
/// # fn main() -> ModelResult<()> {
/// let prefix = String::from("local");
/// let provider = provider_fn(ProviderDescriptor { id: "my-client", ..Default::default() },
///     move |r| {
///         let input = r.messages.last().unwrap().text_content();
///         Ok(ModelResponse::text(&r.model, format!("{prefix}: {input}")))
///     })?;
/// let request = ModelRequest::new("demo", vec![Message::text(Role::User, "hello")]);
/// assert_eq!(provider.complete(&request)?.final_text()?, "local: hello");
/// # Ok(()) }
/// ```
pub fn provider_fn<F>(
    descriptor: ProviderDescriptor,
    complete: F,
) -> ModelResult<impl ModelProvider>
where
    F: Fn(&ModelRequest) -> ModelResult<ModelResponse> + Send + Sync,
{
    check_id(descriptor.id)?;
    Ok(Callback {
        descriptor,
        complete,
    })
}

struct Callback<F> {
    descriptor: ProviderDescriptor,
    complete: F,
}

impl<F> ModelProvider for Callback<F>
where
    F: Fn(&ModelRequest) -> ModelResult<ModelResponse> + Send + Sync,
{
    fn descriptor(&self) -> ProviderDescriptor {
        self.descriptor.clone()
    }

    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps =
            ModelCapabilities::declared(self.descriptor(), env!("CARGO_PKG_VERSION"), model);
        if !self.descriptor.tool_calls {
            caps.tool_calls = ModelSupport::Unsupported;
        }
        if !self.descriptor.text {
            caps.text = ModelSupport::Unsupported;
        }
        caps.streaming = ModelSupport::Unsupported;
        caps.image_input = ModelSupport::Unsupported;
        caps
    }
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        self.preflight(request)?;
        let id = self.descriptor.id;
        crate::common::validate(request, id)?;
        let options = &request.options;
        for (name, requested) in [
            ("max_output_tokens", options.max_output_tokens.is_some()),
            ("temperature", options.temperature.is_some()),
            ("top_p", options.top_p.is_some()),
            ("stop_sequences", !options.stop_sequences.is_empty()),
            ("tool_choice", options.tool_choice != ToolChoice::Auto),
            ("reasoning_effort", options.reasoning_effort.is_some()),
            ("thinking", options.thinking.is_some()),
        ] {
            if requested && !self.descriptor.options.contains(&name) {
                return Err(
                    ProviderError::new(id, ProviderErrorKind::UnsupportedFeature)
                        .with_parameter(name),
                );
            }
        }
        if !self.descriptor.tool_calls
            && (!request.tools.is_empty()
                || request.messages.iter().any(|m| {
                    m.content
                        .iter()
                        .any(|b| !matches!(b, ContentBlock::Text { .. }))
                }))
        {
            return Err(ProviderError::new(
                id,
                ProviderErrorKind::UnsupportedFeature,
            ));
        }
        let check = || {
            if let Some(c) = &request.control {
                c.check()
                    .map_err(|e| ProviderError::new(id, ProviderError::from(e).kind))?;
            }
            Ok::<(), ProviderError>(())
        };
        check()?;
        let result = (self.complete)(request);
        check()?;
        let response = result.map_err(|mut e| {
            e.provider = id.into();
            e
        })?;
        response.validate(id)?;
        if !self.descriptor.tool_calls && response.finish_reason == FinishReason::ToolCalls {
            return Err(ProviderError::new(
                id,
                ProviderErrorKind::UnsupportedFeature,
            ));
        }
        Ok(response)
    }
}
