//! Application registry and convenience facade for default-executor authoring.
//! Custom executor authors can depend on agent360-core without this crate.
pub use agent360_core::{Error, Executor, ModelProvider, Result, Tool, ToolDefinition, TypedTool};
pub use agent360_core::{TurnFinishReason, TurnInput, TurnLimits, TurnOutcome};
mod agent_schema;
/// Verify the bounded schema before committing any work in a multi-stage turn.
pub fn check_generation_schema(schema: &serde_json::Value) -> agent360_core::Result<()> {
    agent_schema::compile("output", schema).map(|_| ())
}
pub mod messaging;
mod model_loop;
mod tool_registry;
pub use agent360_core::{Frame, Processor, ProcessorDecision, Processors, Stage};
pub use agent360_core::{ToolApproval, ToolCall, ToolPolicy, ToolReceipt, ToolRequest};
pub use dispatch::LoopPolicy;
mod lifecycle;
mod recovery;
pub use lifecycle::{TurnEvent, TurnHooks};
pub use recovery::{ErrorProcessors, ProviderRepair};
pub use tool_registry::{AuthorizedCall, ToolRegistry};
mod step_schema;
mod studio_test;
pub use model_loop::{
    Agent, AgentLoop, execute, execute_report, execute_report_with_context, execute_with_trace,
};

mod application;
pub mod selected;
pub mod services;
pub use application::{AgentInput, Application, ComponentHandle, ComponentInfo, ComponentKind};
#[doc(hidden)]
pub use catalog::target as component_target;

mod config;
mod constants;
pub use config::{AgentRegistration, ApplicationConfig, RuntimeSettings};
pub mod tasks;
pub use agent360_core::{Contract, GraphTask, Invocation, TypedTask};
pub use agent360_runtime::graph::{
    BoundaryStep, Decision, END_ID, Effect, ForEach, Graph, GraphRun, Input, Items, Node, START_ID,
    Transition, VersionedPlan, WorkflowBoundaries, boundary_definitions, control,
    control_definitions, controls,
};

mod dispatch;
#[doc(hidden)]
pub use dispatch::upgrade_event;
pub use dispatch::{
    AgentPolicy, AgentStrategy, ChatSurface, Conversation, ConversationMessage, DispatchResult,
    IncomingEvent, LongTermMemory, MemoryEntry, Trigger, TriggeredWorkflow, VerifiedCaller,
};
#[doc(hidden)]
pub use fanout::upgrade_fanout;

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

mod verified;
pub use verified::{AgentRequest, Verified, review_step};
pub mod function_authoring;
pub use function_authoring::{
    AgentContext, AgentOptions, ComponentMetadata, StepContext, StepOptions, WorkflowOptions,
};

mod fanout;
pub use fanout::DeliveryRecord;

mod notifications;
pub use notifications::NotificationRoute;

mod message_agent;
pub use message_agent::MessageAgent;
mod catalog;
mod profiles;
pub use agent360_core::catalog::{CatalogStore, Descriptor, Draft, Snapshot, Workspace, git};
pub use catalog::{GitReleases, LocalSource, public_contract};
pub use profiles::{ApprovedProfiles, ProfileBinding, ProfileChoice};

mod sources;
pub use sources::{
    ProjectSources, Resource as SourceResource, RouteSpan, SourceEntry, SourceFile, SourceManifest,
    SourceWriter, unique_source_map, valid_source_path,
};
mod registry;
pub use agent360_core::catalog::{ComponentDescriptor, RegistryKind};
pub use registry::{DiscoveryScope, Registry};

pub use agent360_core::{AccessRequest, Authorizer, Grant, Operation};

mod human;
mod scheduler;
pub use scheduler::{DeliveryClaim, PendingReview};
mod observation;
pub use human::{ToolAnswer, ToolQuestion};
pub use observation::{EventCursor, Observation, OutputCursor, OutputPage};

pub use agent360_runtime::durable;

pub mod triggers;

pub mod evaluation;

pub mod knowledge;

pub mod delegation;

pub mod releases;

pub mod inventory;
pub mod operator;
pub mod playground;

pub mod workflows;
