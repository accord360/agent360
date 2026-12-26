//! Function-attached authoring macros. See the repository's docs/AUTHORING.md.
//!
//! Handlers stay ordinary callable functions. Only explicitly registered
//! companions enter an application. Input and successful output must implement
//! JsonSchema, with Serde bounds required by the chosen execution adapter.
//!
//! Invalid signatures produce compile errors at the declaration:
//!
//! ```compile_fail
//! #[agent360_sdk::tool]
//! async fn bad(input: u32) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::step]
//! fn bad<T>(input: T) -> agent360_sdk::Result<T> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::tool]
//! fn bad(input: &str) -> agent360_sdk::Result<String> { Ok(input.into()) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::workflow]
//! fn bad(input: u32) -> u32 { input }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::agent]
//! fn bad(input: String) -> agent360_sdk::Result<String> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::tool(typo = "wrong")]
//! fn bad(input: u32) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! struct NoSchema;
//! #[agent360_sdk::tool]
//! fn bad(input: NoSchema) -> agent360_sdk::Result<NoSchema> { Ok(input) }
//! ```
//!
//! ```compile_fail
//! #[agent360_sdk::step]
//! fn bad(input: u32, context: &str) -> agent360_sdk::Result<u32> { Ok(input) }
//! ```
//! Factories use an owned typed result and take no runtime arguments.
//! ```compile_fail
//! #[agent360_sdk::memory(name = "history")]
//! fn history(owner: String) -> agent360_sdk::AgentMemory { agent360_sdk::AgentMemory::new(&owner) }
//! ```
//! ```compile_fail
//! #[agent360_sdk::mcp_server(name = "search")]
//! fn search() -> agent360_sdk::Observability { agent360_sdk::Observability::new() }
//! ```
//! Registration also rejects missing arguments and incompatible providers:
//!
//! ```compile_fail
//! let _ = agent360_sdk::typed_tool!("missing-handler", "Missing handler");
//! ```
//!
//! ```compile_fail
//! let _ = agent360_sdk::agent_registration!("bad-provider", "Instructions", "fixture", std::sync::Arc::new(()), []);
//! ```
//!
//! Named arguments require owned identifiers.
//! ```compile_fail
//! #[agent360_sdk::tool(args)]
//! fn borrowed(text: &str) -> u32 { text.len() as u32 }
//! ```
//! ```compile_fail
//! #[agent360_sdk::tool(args)]
//! fn destructure((x, y): (i32, i32)) -> i32 { x + y }
//! ```
pub use agent360_macros::{agent, agent_registration, step, tool, typed_tool, workflow};

pub use crate::project::{
    AuthoredNotification as NotificationRoute, McpServer, TriggerKind, WebhookAccess,
    WorkflowTrigger,
};
pub use crate::{
    AgentChannel, AgentProcessor, ConnectedApp, Function, LlmAgent, ProjectBindings as Bindings,
    ReplyPolicy, RuntimeWorkspace as AgentWorkspace, Sandbox, isolation::Skill,
};
use crate::{JsonSchema, Result};
pub use crate::{Observability, observability};
pub use agent360_macros::{model_profile, notification, trigger};
use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;

/// A reusable, typed tool. Creation and direct unit testing never publish it
/// or grant access. The caller must bind the selected tool to each consumer.
pub struct Tool<I, O> {
    function: Function<I, O>,
    effect: crate::Effect,
    approval: bool,
}

impl<I: DeserializeOwned + JsonSchema + 'static, O: Serialize + JsonSchema + 'static> Tool<I, O> {
    pub fn new(
        name: &str,
        description: &str,
        handler: impl Fn(I) -> Result<O> + Send + Sync + 'static,
    ) -> Self {
        Self {
            function: Function::new(name, description, handler),
            effect: crate::Effect::Reconcile,
            approval: false,
        }
    }

    pub fn effect(mut self, effect: crate::Effect) -> Self {
        self.effect = effect;
        self
    }
    pub fn require_approval(mut self) -> Self {
        self.approval = true;
        self
    }
    pub fn call(&self, input: I) -> Result<O> {
        self.function.call(input)
    }

    pub fn name(&self) -> &str {
        &self.function.name
    }

    pub fn registration(&self) -> (String, Arc<dyn crate::Tool>) {
        let (key, body) = self.function.as_tool(self.name());
        (
            key,
            Arc::new(DeclaredTool {
                body,
                effect: self.effect,
                approval: self.approval,
            }),
        )
    }
}

struct DeclaredTool {
    body: Arc<dyn crate::Tool>,
    effect: crate::Effect,
    approval: bool,
}
impl crate::Tool for DeclaredTool {
    fn minimum_effect(&self) -> Option<crate::Effect> {
        Some(self.effect)
    }
    fn requires_approval(&self) -> bool {
        self.approval
    }
    fn definition(&self) -> crate::ToolDefinition {
        self.body.definition()
    }
    fn output_schema(&self) -> Option<serde_json::Value> {
        self.body.output_schema()
    }
    fn validate_input(&self, input: &serde_json::Value) -> Result<()> {
        self.body.validate_input(input)
    }
    fn invoke(&self, input: serde_json::Value) -> Result<serde_json::Value> {
        self.body.invoke(input)
    }
}

mod named;
mod step;
pub use step::{WorkflowStep, isolated_call, scoped_step};
mod workflow;
pub use agent360_macros::{
    channel, connected_app, data_table, mcp_server, memory, processor, sandbox, skill, storage,
    workspace,
};
pub use named::*;
pub(crate) use workflow::OptionalWorkflow;
pub use workflow::Workflow;
