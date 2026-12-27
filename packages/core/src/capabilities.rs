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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Media {
    Text,
    Image,
    Audio,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preference {
    Low,
    Balanced,
}

/// Only strict needs participate in eligibility. Preferences never authorize a call.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelNeeds {
    pub input: Vec<Media>,
    pub output: Vec<Media>,
    pub operations: Vec<ModelOperation>,
    pub live: bool,
    pub cost: Option<Preference>,
    pub latency: Option<Preference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceScope {
    Ordinary,
    Offline,
    Live,
}

impl ModelNeeds {
    pub fn include(&mut self, other: &Self) {
        self.live |= other.live;
        fn extend<T: Copy + Eq>(dst: &mut Vec<T>, src: &[T]) {
            for &item in src {
                if !dst.contains(&item) {
                    dst.push(item)
                }
            }
        }
        extend(&mut self.input, &other.input);
        extend(&mut self.output, &other.output);
        extend(&mut self.operations, &other.operations);
    }

    /// Scope of the weakest required proof for the synchronous text transport.
    pub fn validate(
        &self,
        caps: &ModelCapabilities,
        streaming: bool,
    ) -> Result<EvidenceScope, &'static str> {
        let mut ops = self.operations.clone();
        for (list, output) in [(&self.input, false), (&self.output, true)] {
            for media in list {
                match (media, output) {
                    (Media::Text, _) => ops.push(ModelOperation::Text),
                    (Media::Image, false) => return Err("image_input_transport"),
                    (Media::Image, true) => return Err("image_output_transport"),
                    (Media::Audio, false) => return Err("audio_input_transport"),
                    (Media::Audio, true) => return Err("audio_output_transport"),
                    (Media::Video, false) => return Err("video_input_transport"),
                    (Media::Video, true) => return Err("video_output_transport"),
                }
            }
        }
        if self.live && ops.is_empty() {
            ops.push(ModelOperation::Text);
        }
        let mut scope = EvidenceScope::Ordinary;
        for op in ops {
            if op == ModelOperation::ImageInput {
                return Err("image_input_transport");
            }
            if op == ModelOperation::Streaming && !streaming {
                return Err("streaming_transport");
            }
            let ModelSupport::Tested(e) = caps.support(op) else {
                return Err(op.parameter());
            };
            if e.suite.trim().is_empty()
                || e.version.trim().is_empty()
                || caps.adapter.is_empty()
                || caps.model.is_empty()
            {
                return Err(op.parameter());
            }
            match e.environment {
                EvidenceEnvironment::Offline if self.live => return Err(op.parameter()),
                EvidenceEnvironment::Offline => scope = EvidenceScope::Offline,
                EvidenceEnvironment::Live if scope == EvidenceScope::Ordinary => {
                    scope = EvidenceScope::Live
                }
                _ => {}
            }
        }
        Ok(scope)
    }
}
