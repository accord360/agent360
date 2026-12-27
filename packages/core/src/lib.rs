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

mod progress;
pub use progress::*;
mod turn;
pub use turn::*;
mod control;
pub use control::*;
mod model;
pub use model::*;
mod stream;
pub use stream::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// A bounded, fully decoded sequence. Only the agent registry can dispatch it.
pub struct ToolProgram {
    /// Optional earlier boolean result or result field required for each call.
    pub conditions: Vec<Option<(usize, Option<String>)>>,
    pub version: String,
    pub calls: Vec<(String, Value)>,
    pub returns: Vec<usize>,
}
pub trait Tool: Send + Sync {
    fn program_tools(&self) -> Option<&[String]> {
        None
    }
    fn program(&self, _input: &Value) -> Result<Option<ToolProgram>> {
        Ok(None)
    }
    /// A typed clarification before entering the effectful handler.
    fn question(&self) -> Option<(&str, &Value)> {
        None
    }
    /// Minimum recovery policy declared by a typed implementation.
    fn minimum_effect(&self) -> Option<composition::Effect> {
        None
    }
    /// Reviewed bindings must preserve approval across role changes.
    fn requires_approval(&self) -> bool {
        false
    }
    fn binding(&self) -> Option<&composition::BindingContract> {
        None
    }
    /// Declared nested edges. An empty set confers no project access.
    fn references(&self) -> Vec<ComponentCall> {
        vec![]
    }
    fn invoke_scoped(
        &self,
        arguments: Value,
        context: &Invocation,
        _project: composition::RunProject<'_>,
    ) -> Result<Value> {
        self.invoke_with_context(arguments, context)
    }
    /// Validate without effects before a batch starts.
    fn validate_input(&self, arguments: &Value) -> Result<()>;
    fn definition(&self) -> ToolDefinition;
    /// Optional output schema for authoring and tooling metadata.
    fn output_schema(&self) -> Option<Value> {
        None
    }
    fn invoke(&self, arguments: Value) -> Result<Value>;
    /// Override to poll shared execution control inside a cooperative custom tool.
    fn invoke_with_context(&self, arguments: Value, context: &Invocation) -> Result<Value> {
        context.check_control()?;
        self.invoke(arguments)
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_pin: Option<catalog::git::RunPin>,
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

mod processor;
pub use processor::*;
mod tool_policy;
pub use tool_policy::*;
mod tools;
pub use tools::TypedTool;

/// Minimal synchronous text execution seam for any executor.
///
/// The executor binds its own configuration, providers and tools. Calling this
/// directly does not record a run or provide durability. Errors are execution
/// failures; panics are not caught. Context-aware execution supports cooperative
/// cancellation and deadlines; async/token-streaming contracts remain deferred.
pub trait Executor: Send + Sync {
    fn execute_in(
        &self,
        input: &str,
        context: &Invocation,
        _host: Option<&dyn StepHost>,
    ) -> ExecutionReport {
        self.execute_report(input, context)
    }
    fn tool_definitions(&self) -> Vec<ToolDefinition> {
        Vec::new()
    }
    /// Output schemas are optional for legacy and custom executors.
    fn tool_contracts(&self) -> Vec<(ToolDefinition, Option<Value>)> {
        self.tool_definitions()
            .into_iter()
            .map(|definition| (definition, None))
            .collect()
    }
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

mod delivery;
pub use delivery::*;

pub mod catalog;

mod authorization;
pub use authorization::{AccessRequest, Authorizer, Grant, Operation};

mod capabilities;
pub use capabilities::*;

pub mod evidence;

pub mod repository;

pub mod composition;
