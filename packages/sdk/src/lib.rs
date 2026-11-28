//! Application registry and convenience facade for default-harness authoring.
//! Custom harness authors can depend on agent360-core without this crate.
pub use agent360_core::{Error, Executor, ModelProvider, Result, Tool, ToolDefinition, TypedTool};
pub use agent360_harness::{Agent, Harness, execute};

mod application;
pub use application::{Agent360Harness, ComponentInfo, ComponentKind};

mod config;
mod constants;
pub use config::{AgentRegistration, HarnessConfig, RuntimeSettings};
pub mod tasks;
pub use agent360_core::{Contract, GraphTask, Invocation, TypedTask};
pub use agent360_runtime::graph::{Effect, Graph, GraphRun, Input, Node, Transition};

mod dispatch;
pub use dispatch::{
    AgentPolicy, AgentStrategy, Binding, ChatSurface, Conversation, ConversationMessage,
    DispatchResult, IncomingEvent, LongTermMemory, MemoryEntry, Trigger, VerifiedCaller,
};

mod identity;
pub use identity::{RuntimeUser, SurfaceUser};

pub use dispatch::{ConversationHistory, ToolHistoryPolicy};

mod startup;
pub use startup::{ApiAdapter, CliConfig};
