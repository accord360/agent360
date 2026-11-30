//! User-facing lifecycle updates, never model thoughts, prompts or tool payloads.
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPhase {
    Started,
    ModelStarted,
    ToolStarted,
    ToolSucceeded,
    ToolFailed,
    PreparingResponse,
    Completed,
    Failed,
    Cancelled,
    DeadlineExceeded,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentProgress {
    pub agent: String,
    pub phase: AgentPhase,
    /// Registered tool name only; no arguments, results or remote error text.
    pub tool: Option<String>,
}
impl AgentProgress {
    pub fn message(&self) -> String {
        let tool = self
            .tool
            .as_deref()
            .unwrap_or("tool")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        match self.phase {
            AgentPhase::Started | AgentPhase::ModelStarted => "Working on your request…".into(),
            AgentPhase::ToolStarted => format!("Using {tool}…"),
            AgentPhase::ToolSucceeded => format!("Finished {tool}."),
            AgentPhase::ToolFailed => format!("{tool} failed."),
            AgentPhase::PreparingResponse | AgentPhase::Completed => {
                "Preparing your response…".into()
            }
            AgentPhase::Failed => "The request failed. Please try again.".into(),
            AgentPhase::Cancelled => "Stopping the run…".into(),
            AgentPhase::DeadlineExceeded => "The run reached its time limit.".into(),
        }
    }
}
/// Synchronous, observational callback. Implementations must not panic or change execution.
/// Callbacks can coalesce display updates; no private reasoning belongs here.
pub trait ProgressSink: Send + Sync {
    fn emit(&self, progress: AgentProgress);
}
impl fmt::Debug for dyn ProgressSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProgressSink")
    }
}
