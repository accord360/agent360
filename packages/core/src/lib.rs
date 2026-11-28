//! AgentLoop-independent public Agent360 foundation. No provider credentials belong in messages.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

pub const API_VERSION: &str = "v1";
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDefinition>,
    /// Explicit provider-specific options; never store credentials here.
    pub extensions: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModelResponse {
    Text { text: String },
    ToolCall { name: String, arguments: Value },
}

/// Synchronous text-only bootstrap interface; streaming and async are deferred.
pub trait ModelProvider: Send + Sync {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse>;
}

pub trait Tool: Send + Sync {
    fn definition(&self) -> ToolDefinition;
    /// Optional output schema for authoring and tooling metadata.
    fn output_schema(&self) -> Option<Value> {
        None
    }
    fn invoke(&self, arguments: Value) -> Result<Value>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    WaitingForInput,
    WaitingForApproval,
    Paused,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunEvent {
    pub sequence: u64,
    pub status: RunStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub schema_version: u32,
    pub id: String,
    pub status: RunStatus,
    pub input: String,
    pub output: Option<String>,
    pub error: Option<String>,
    pub events: Vec<RunEvent>,
}

/// Lifecycle storage only. Implementations must atomically compare the sequence,
/// update the snapshot, and append the next event. This is not a worker lease API.
pub trait RunStore: Send + Sync {
    /// Optional execution/conversation state capability; custom stores may omit it.
    fn state_store(&self) -> Option<&dyn StateStore> {
        None
    }
    fn create(&self, run: RunRecord) -> Result<()>;
    fn get(&self, id: &str) -> Result<RunRecord>;
    fn save(&self, expected_sequence: u64, run: RunRecord) -> Result<()>;
}

mod tools;
pub use tools::TypedTool;

/// Minimal synchronous text execution seam for any executor.
///
/// The executor binds its own configuration, providers and tools. Calling this
/// directly does not record a run or provide durability. Errors are execution
/// failures; panics are not caught. Async, streaming and cancellation are deferred.
pub trait Executor: Send + Sync {
    fn execute_report(&self, input: &str, context: &Invocation) -> ExecutionReport {
        ExecutionReport {
            result: self.execute_with_context(input, context),
            tools: vec![],
        }
    }
    fn execute_with_context(&self, input: &str, _: &Invocation) -> Result<String> {
        self.execute(input)
    }
    fn execute(&self, input: &str) -> Result<String>;
}

pub mod platform;
pub use platform::*;
pub mod telemetry;
