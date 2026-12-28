//! Public Agent360 SDK for application definitions, orchestration and startup.
pub use agent360_application::*;
pub use agent360_core::{
    AgentPhase, AgentProgress, ComponentCall, ContentBlock, Continuation, EvidenceEnvironment,
    EvidenceScope, ExecutionControl, FinishReason, GenerationOptions, Media, Message,
    ModelCapabilities, ModelEvidence, ModelNeeds, ModelOperation, ModelRequest, ModelResponse,
    ModelResult, ModelSupport, Preference, ProgressSink, ProviderDescriptor, ProviderError,
    ProviderErrorKind, ReasoningCapabilities, ReasoningEffort, Role, RunStatus, RunStore,
    StateStore, StopReason, Thinking, ThinkingLevel, TokenUsage, ToolChoice, unix_time_ms,
};
pub use agent360_core::{DeltaStream, ModelDelta, StreamingModel, stream_checked};
pub use schemars as schema;

pub use agent360_adapters::bootstrap;
pub use agent360_adapters::incoming::api::http::server;
pub use agent360_adapters::isolation;
pub use agent360_adapters::observability;
pub use agent360_adapters::{CliConfig, RUNS_ROUTE, RunApi, incoming, outgoing, slack};
pub use agent360_macros::observability;
pub use agent360_providers::ApiKey;
pub use agent360_storage::{MemoryRunStore, PostgresStore, SqliteStore};
pub use bootstrap::{
    Adapter, ApplicationDefinition, Component, IdentityPolicy, LaunchApp, LaunchConfig,
    LaunchStore, SlackAgent, SlackFixture, StorageCapabilities, StoragePlan, StorageRole,
    StorageServices, StoreBinding, api_requirement,
};
pub use observability::Observability;
pub use server::{Route, ServerSettings};

extern crate self as agent360_sdk;
pub use agent360_macros::{
    agent, agent_registration, build_inputs, compiled_project, launch, project, project_source,
    register, step, tool, typed_tool, workflow,
};

pub mod authoring;
mod code_mode;
pub use code_mode::CodeMode;
mod capabilities;
mod generation;
pub use capabilities::{AgentServices, Voice};
pub mod guardrails;
pub use generation::{AgentSelection, Generated, GenerationStream};
mod remote_typescript;
mod thread_stream;
pub use remote_typescript::{RemoteJob, RemoteTypescript, RemoteWorker, WorkerIsolation};
pub use thread_stream::{ThreadReply, ThreadStream};
pub mod launch;
pub use authoring::{
    AgentMemory, AgentWorkspace, ApplicationStorage, DataTable, LongTerm, ModelBinding,
    ModelProfile, ProfileDefaults, ProviderProfile, Scope, ShortTerm, TriggerKind, WebhookAccess,
    WorkflowTrigger, channel, connected_app, data_table, mcp_server, memory, model_profile,
    notification, processor, sandbox, skill, storage, trigger, workspace,
};
pub use launch::Launcher;
pub mod messaging;
pub mod migration;
pub mod project;
pub use project::{
    AgentIdentity, AgentSandbox, Configured, Identity, RuntimeWorkspaceView, SandboxBuilder,
    WorkspaceBuilder, WorkspaceDefinition, WorkspaceRuntime,
};
pub mod workspace;
pub use project::{
    AgentChannel, AgentProcessor, AgentSettings, LlmAgent, ModelProcessor, Project, ProjectAgent,
    ProjectBindings, ProjectBuilder, ProjectMemory, ProjectResource, ProjectSource, ProjectStorage,
    ProjectTable, ProjectTrigger, ReplyPolicy, ReportArtifact, RuntimeWorkspace, Sandbox,
    SandboxHandle, TableHandle, TableRow, WorkspaceHandle,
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
pub use authoring::{Workflow, WorkflowStep};
pub use builder::{AgentBuilder, BuiltAgent, Model};
pub use host::{
    ApplicationBuilder, BusyPolicy, Chat, Host, RunHandle, Session, WorkSignal, WorkflowBuilder,
};
pub use sequence::{
    Branch, ConditionalPaths, Each, Indexed, ItemOutcome, Sequence, StartedWorkflow, TypedStep, map,
};
#[doc(hidden)]
pub use serde as __serde;

/// Common authoring surface. Existing low-level exports remain available at the crate root.
/// Common author-facing declarations. Runtime adapter traits stay qualified.
pub mod prelude {
    pub use crate::authoring::{AgentChannel, AgentProcessor, LlmAgent, WorkflowStep};
    pub use crate::authoring::{
        AgentMemory, AgentWorkspace, ApplicationStorage, DataTable, LongTerm, McpServer,
        ModelProfile, ShortTerm, Tool, Workflow,
    };
    pub use crate::authoring::{Bindings, Named, NotificationRoute, Skill};
    pub use crate::builder::{Anthropic, Bedrock, Gemini, OpenAI};
    pub use crate::{
        AgentBuilder, ApplicationBuilder, DiscoveryScope, ForEach, LongTermMemory, Model, Project,
        ProjectAgent, ProjectBindings, ProjectBuilder, ProjectResource, ProjectSource,
        ProjectTable, RegistryKind, Result, RuntimeWorkspace, Sandbox, VerifiedCaller,
        WorkflowBoundaries, WorkflowBuilder, project_source, step, tool, workflow,
    };
    pub use crate::{
        BusyPolicy, ModelOperation, Session, TurnFinishReason, TurnInput, TurnLimits, TurnOutcome,
    };
    pub use crate::{
        Callable, ConnectedApp, Effect, Function, Observability, ReplyPolicy, Scope, TriggerKind,
        WebhookAccess, WorkflowTrigger, agent, builtins, channel, connected_app, data_table,
        mcp_server, memory, model_profile, notification, observability, processor, project,
        sandbox, skill, storage, trigger, workspace,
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
    AppAdapter, AppOperation, AppRequirement, ChatSurfaceKind, ConnectedApp, TriggerPreset,
};
mod binding;
pub use agent360_core::composition::{RunComponent, RunProject};
pub use binding::Callable;
pub mod composition;
pub use composition::{DefinitionRef, Function, Occurrence, UseRef, UseRole};
pub mod builtins;

/// Scoped workspace capabilities and trusted execution adapters.
pub use isolation::mounted;
pub use mounted::WorkspaceSession;
