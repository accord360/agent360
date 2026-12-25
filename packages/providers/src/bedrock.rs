//! Amazon Bedrock Runtime Chat Completions with a Bedrock API key.
use crate::{
    ApiKey, ModelProvider, ModelRequest, ModelResponse, ModelResult, OpenAiProvider,
    ProviderDescriptor, ProviderError, ProviderErrorKind, TransportConfig,
};

/// Supports models offering Chat Completions. AWS SigV4 and Converse are separate protocols.
pub struct BedrockProvider(OpenAiProvider);

impl BedrockProvider {
    /// Select a commercial AWS region, for example `us-east-1`.
    pub fn new(region: &str, key: ApiKey) -> ModelResult<Self> {
        Self::with_config(key, regional_config(region)?)
    }

    /// Override the trusted API root (including `/openai/v1/`) or transport limits.
    pub fn with_config(key: ApiKey, config: TransportConfig) -> ModelResult<Self> {
        OpenAiProvider::build("bedrock", key, config).map(Self)
    }
}

fn regional_config(region: &str) -> ModelResult<TransportConfig> {
    if region.is_empty()
        || region.len() > 63
        || region.starts_with('-')
        || region.ends_with('-')
        || !region
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(ProviderError::new(
            "bedrock",
            ProviderErrorKind::InvalidConfiguration,
        ));
    }
    Ok(TransportConfig::new(format!(
        "https://bedrock-runtime.{region}.amazonaws.com/openai/v1/"
    )))
}

impl ModelProvider for BedrockProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        self.0.descriptor()
    }
    fn capabilities(&self, model: &str) -> agent360_core::ModelCapabilities {
        self.0.capabilities(model)
    }
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        self.0.complete(request)
    }
}

#[test]
fn commercial_region_uses_bedrock_runtime() {
    assert_eq!(
        regional_config("us-east-1").unwrap().base_url,
        "https://bedrock-runtime.us-east-1.amazonaws.com/openai/v1/"
    );
}
