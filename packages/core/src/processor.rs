//! Ordered, synchronous decisions. Only the engine can modify a frame.
use crate::{Error, Invocation, Result, telemetry};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Input,
    Context,
    Model,
    Tool,
    ToolResult,
    Output,
}

/// A private read-only view. No credentials, trace metadata or continuations.
pub struct Frame<'a> {
    pub value: &'a Value,
    pub model: &'a str,
    pub tool: Option<&'a str>,
}

pub enum ProcessorDecision {
    /// Replace only textual content. Revalidation follows the full pipeline.
    ReplaceText(String),
    Allow,
    Deny,
    /// JSON pointers relative to the frame value. The empty pointer masks the entire value.
    Redact(Vec<String>),
}

pub trait Processor: Send + Sync {
    fn apply(&self, stage: Stage, frame: Frame<'_>) -> ProcessorDecision;
}
impl<F> Processor for F
where
    F: Fn(Stage, Frame<'_>) -> ProcessorDecision + Send + Sync,
{
    fn apply(&self, stage: Stage, frame: Frame<'_>) -> ProcessorDecision {
        self(stage, frame)
    }
}

#[derive(Clone, Default)]
pub struct Processors(Vec<Arc<dyn Processor>>);
impl std::fmt::Debug for Processors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Processors").field(&self.0.len()).finish()
    }
}
impl Processors {
    pub fn push(&mut self, processor: impl Processor + 'static) {
        self.0.push(Arc::new(processor));
    }
    pub fn prepend(&mut self, mut earlier: Self) {
        earlier.0.append(&mut self.0);
        *self = earlier;
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn process(
        &self,
        stage: Stage,
        model: &str,
        tool: Option<&str>,
        value: &mut Value,
        context: &Invocation,
    ) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        let mut signal = telemetry::Operation::start(telemetry::POLICY);
        let mut deny = || {
            signal.reason(telemetry::Reason::Forbidden);
            Error("processor denied".into())
        };
        for processor in &self.0 {
            context.check_control()?;
            let decision = processor.apply(stage, Frame { value, model, tool });
            context.check_control()?;
            match decision {
                ProcessorDecision::ReplaceText(text) => {
                    if !value.is_string() {
                        return Err(deny());
                    }
                    *value = Value::String(text)
                }
                ProcessorDecision::Allow => {}
                ProcessorDecision::Deny => return Err(deny()),
                ProcessorDecision::Redact(paths) => {
                    if paths.is_empty() {
                        return Err(deny());
                    }
                    for path in paths {
                        let field = value.pointer_mut(&path).ok_or_else(&mut deny)?;
                        *field = Value::String("[REDACTED]".into());
                    }
                }
            }
        }
        signal.success();
        Ok(())
    }
}
