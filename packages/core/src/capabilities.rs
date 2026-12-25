//! Per-operation model evidence. Never infer a live vendor guarantee from protocol tests.
use crate::{
    ModelResult, ProviderDescriptor, ProviderError, ProviderErrorKind, ReasoningCapabilities,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelOperation {
    Text,
    ImageInput,
    ToolCalls,
    Streaming,
    StructuredOutput,
}

impl ModelOperation {
    fn parameter(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::ImageInput => "image_input",
            Self::ToolCalls => "tool_calls",
            Self::Streaming => "streaming",
            Self::StructuredOutput => "structured_output",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceEnvironment {
    Offline,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelEvidence {
    pub adapter: &'static str,
    pub version: &'static str,
    pub model: &'static str,
    pub operation: ModelOperation,
    pub suite: &'static str,
    pub environment: EvidenceEnvironment,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelSupport {
    Unknown,
    Unsupported,
    Preview,
    Declared,
    Tested(ModelEvidence),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCapabilities {
    pub adapter: &'static str,
    pub version: &'static str,
    pub model: String,
    pub reasoning: ReasoningCapabilities,
    pub options: &'static [&'static str],
    pub text: ModelSupport,
    pub image_input: ModelSupport,
    pub tool_calls: ModelSupport,
    pub streaming: ModelSupport,
    pub structured_output: ModelSupport,
}

impl ModelCapabilities {
    pub fn declared(descriptor: ProviderDescriptor, version: &'static str, model: &str) -> Self {
        use ModelSupport::*;
        Self {
            adapter: descriptor.id,
            version,
            model: model.into(),
            options: descriptor.options,
            reasoning: Default::default(),
            text: if descriptor.text { Declared } else { Unknown },
            tool_calls: if descriptor.tool_calls {
                Declared
            } else {
                Unknown
            },
            image_input: Unknown,
            streaming: Unknown,
            structured_output: Unknown,
        }
    }

    pub fn support(&self, operation: ModelOperation) -> ModelSupport {
        let support = match operation {
            ModelOperation::Text => self.text,
            ModelOperation::ImageInput => self.image_input,
            ModelOperation::ToolCalls => self.tool_calls,
            ModelOperation::Streaming => self.streaming,
            ModelOperation::StructuredOutput => self.structured_output,
        };
        if let ModelSupport::Tested(e) = support
            && (!e.passed
                || e.adapter != self.adapter
                || e.version != self.version
                || e.model != self.model
                || e.operation != operation
                || e.suite.is_empty()
                || e.version.is_empty())
        {
            return ModelSupport::Unknown;
        }
        support
    }

    /// Explicit requirements need a passing contract test for this exact binding.
    pub fn require(&self, requirements: &[ModelOperation]) -> ModelResult<()> {
        for &op in requirements {
            match self.support(op) {
                ModelSupport::Tested(_) => (),
                status => {
                    let detail = if status == ModelSupport::Unsupported {
                        "unsupported operation"
                    } else {
                        "unverified operation"
                    };
                    return Err(ProviderError::new(
                        self.adapter,
                        ProviderErrorKind::UnsupportedFeature,
                    )
                    .with_parameter(op.parameter())
                    .with_detail(detail));
                }
            }
        }
        Ok(())
    }
}
