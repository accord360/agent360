//! Per-turn execution contracts. Limits apply to logical calls, including failed attempts.
use crate::{ExecutionControl, FinishReason, Result, ToolExchange};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TurnLimits {
    /// One unit per provider request and per tool invocation.
    pub max_calls: Option<usize>,
    pub max_model_calls: Option<usize>,
    pub max_tool_calls: Option<usize>,
    /// Absolute time, shared with providers and cooperative tools.
    pub deadline_unix_ms: Option<u64>,
}

impl TurnLimits {
    /// The caller can tighten the configured policy but cannot relax it.
    pub fn intersect(self, other: Self) -> Self {
        fn earliest<T: Ord>(a: Option<T>, b: Option<T>) -> Option<T> {
            a.into_iter().chain(b).min()
        }
        Self {
            max_calls: earliest(self.max_calls, other.max_calls),
            max_model_calls: earliest(self.max_model_calls, other.max_model_calls),
            max_tool_calls: earliest(self.max_tool_calls, other.max_tool_calls),
            deadline_unix_ms: earliest(self.deadline_unix_ms, other.deadline_unix_ms),
        }
    }
}

#[derive(Clone)]
pub struct TurnInput {
    pub text: String,
    pub control: ExecutionControl,
    pub output_schema: Option<Value>,
}
impl TurnInput {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            control: Default::default(),
            output_schema: None,
        }
    }
    pub fn with_control(mut self, control: ExecutionControl) -> Self {
        self.control = control;
        self
    }
    pub fn with_output_schema(mut self, schema: Value) -> Self {
        self.output_schema = Some(schema);
        self
    }
}

/// Diagnostic metadata only. Never include prompts, provider output or tool payloads.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AgentLoopRecord {
    pub agent: String,
    pub finish: TurnFinishReason,
    pub iterations: Vec<ModelIteration>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ModelIteration {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub span_ids: Vec<String>,
    pub model: String,
    pub attempts: usize,
    pub replayed: bool,
    pub cached: bool,
    pub responded: bool,
    pub model_ms: u64,
    pub requested: usize,
    pub tools: Vec<ToolActivity>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolActivity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_id: Option<String>,
    pub name: String,
    pub succeeded: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnFinishReason {
    Completed,
    BudgetExhausted,
    Cancelled,
    DeadlineExceeded,
    InvalidOutput,
    Failed,
}

/// A failed turn retains its attempts and the last response's provider finish reason.
/// Exchanges may contain private arguments and results. Do not log them.
pub struct TurnOutcome {
    pub finish_reason: TurnFinishReason,
    pub model_finish_reason: Option<FinishReason>,
    pub model_calls: usize,
    pub tools: Vec<ToolExchange>,
    pub result: Result<String>,
}
