//! Application registry and convenience facade for default-executor authoring.
//! Custom executor authors can depend on agent360-core without this crate.
pub use agent360_core::{Error, Executor, ModelProvider, Result, Tool, ToolDefinition, TypedTool};
mod model_loop;
pub use model_loop::{
    Agent, AgentLoop, execute, execute_report, execute_report_with_context, execute_with_trace,
};

mod application;
pub use application::{Application, ComponentInfo, ComponentKind};

mod config;
mod constants;
pub use config::{AgentRegistration, ApplicationConfig, RuntimeSettings};
pub mod tasks;
pub use agent360_core::{Contract, GraphTask, Invocation, TypedTask};
pub use agent360_runtime::graph::{Effect, Graph, GraphRun, Input, Node, Transition};

mod dispatch;
pub use dispatch::{
    AgentPolicy, AgentStrategy, ChatSurface, Conversation, ConversationMessage, DispatchResult,
    IncomingEvent, LongTermMemory, MemoryEntry, Trigger, TriggeredWorkflow, VerifiedCaller,
};

mod control;
mod identity;
pub use identity::{RuntimeUser, SurfaceUser};

pub use dispatch::{ConversationHistory, ToolHistoryPolicy};

mod startup;
pub use startup::{ApiAdapter, CliAdapter, RunnableApplication};

mod authoring;
pub mod settings;
pub use authoring::{inferred_tool, named_tool};
pub use schemars::JsonSchema;

pub mod function_authoring;
pub use function_authoring::{
    AgentContext, AgentOptions, ComponentMetadata, StepContext, StepOptions, WorkflowOptions,
};

mod fanout;
pub use fanout::DeliveryRecord;

mod notifications;
pub use notifications::NotificationRoute;
