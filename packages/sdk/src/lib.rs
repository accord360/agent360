//! Public Agent360 SDK for application definitions, orchestration and startup.
pub use agent360_application::*;
pub use agent360_core::{
    AgentPhase, AgentProgress, ComponentCall, ContentBlock, Continuation, EvidenceEnvironment,
    ExecutionControl, FinishReason, GenerationOptions, Message, ModelCapabilities, ModelEvidence,
    ModelOperation, ModelRequest, ModelResponse, ModelResult, ModelSupport, ProgressSink,
    ProviderDescriptor, ProviderError, ProviderErrorKind, ReasoningCapabilities, ReasoningEffort,
    Role, RunStatus, RunStore, StateStore, StopReason, Thinking, ThinkingLevel, TokenUsage,
    ToolChoice, unix_time_ms,
};
pub use agent360_core::{DeltaStream, ModelDelta, StreamingModel, stream_checked};
pub use schemars as schema;

pub use agent360_adapters::bootstrap;
pub use agent360_adapters::isolation;
pub use agent360_adapters::observability;
pub use agent360_adapters::{CliConfig, RUNS_ROUTE, RunApi, incoming, outgoing, slack};
pub use agent360_providers::ApiKey;
pub use agent360_storage::{MemoryRunStore, PostgresStore, SqliteStore};
pub use bootstrap::{
    Adapter, ApplicationDefinition, Component, IdentityPolicy, LaunchApp, LaunchConfig,
    LaunchStore, SlackAgent, SlackFixture, StorageCapabilities, StoragePlan, StorageRole,
    StorageServices, StoreBinding, api_requirement,
};

extern crate self as agent360_sdk;
pub use agent360_macros::{
    agent, agent_registration, project, project_source, register, step, tool, typed_tool, workflow,
};

pub mod authoring;
pub mod messaging;
pub mod project;
pub mod workspace;
pub use project::{
    ModelProcessor, Project, ProjectAgent, ProjectBindings, ProjectBuilder, ProjectMemory,
    ProjectResource, ProjectSource, ProjectStorage, ProjectTable, ProjectTrigger, ReplyPolicy,
    ReportArtifact, RuntimeWorkspace, SandboxHandle, SandboxPolicy, TableHandle, TableRow,
    WorkspaceHandle,
};

pub use agent360_adapters::incoming::{api, cli};

pub use agent360_core::{
    ChildOutcome, DeliveryInput, DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink,
    FanOutInput, FanOutItem, FanOutOptions, FanOutReport,
};

pub use agent360_core::{McpServer, RunRecord, StepHost, StoreCaps, TaskOutcome, VersionedState};

pub use agent360_core::{Notification, NotificationConversation, ResolvedNotification};

mod builder;
mod host;
mod sequence;
pub use builder::{AgentBuilder, BuiltAgent, Model};
pub use host::{ApplicationBuilder, BusyPolicy, Chat, Host, RunHandle, Session, WorkflowBuilder};
pub use sequence::{Sequence, TypedStep};
#[doc(hidden)]
pub use serde as __serde;

/// Common authoring surface. Existing low-level exports remain available at the crate root.
pub mod prelude {
    pub use crate::builder::{Anthropic, Bedrock, Gemini, OpenAI};
    pub use crate::{
        AgentBuilder, ApplicationBuilder, DiscoveryScope, ForEach, LongTermMemory, Model, Project,
        ProjectAgent, ProjectBindings, ProjectBuilder, ProjectResource, ProjectSource,
        ProjectTable, RegistryKind, Result, RuntimeWorkspace, SandboxPolicy, VerifiedCaller,
        WorkflowBuilder, project_source, step, tool, workflow,
    };
    pub use crate::{
        BusyPolicy, ModelOperation, Session, TurnFinishReason, TurnInput, TurnLimits, TurnOutcome,
    };
    pub use crate::{Frame, Processor, ProcessorDecision, Processors, Stage};
    pub use crate::{ProjectMemory, ProjectStorage};
    pub use crate::{ToolApproval, ToolCall, ToolPolicy, ToolReceipt, ToolRegistry, ToolRequest};
    pub use agent360_providers::EchoProvider;
}

pub use agent360_core::telemetry::vocabulary as telemetry;
pub use agent360_core::telemetry::{Reason as DiagnosticReason, observe, policy_fallback};

pub use sequence::{IsolatedStep, StepDefinition, TypedIsolatedStep};

pub use agent360_core::evidence;

pub use agent360_adapters::connections;

pub use agent360_adapters::operator_client;

pub mod sources;

pub use project::{
    AppAdapter, AppOperation, AppRequirement, ChatSurfaceKind, ConnectedApp, McpServerDefinition,
    TriggerPreset,
};
mod binding;
pub use agent360_core::composition::{RunComponent, RunProject};
pub use binding::Callable;
pub mod composition;
pub use composition::{DefinitionRef, Function, Occurrence, UseRef, UseRole};
pub mod builtins;
