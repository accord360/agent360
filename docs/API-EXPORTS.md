# Public export snapshot

Rustdoc root names by crate before (9a4b439) and after. Counts include modules and reexports once per spelling. Expand modules in cargo doc for nested APIs. The SDK prelude is the recommended import. Other roots remain advanced APIs with their existing paths.

## agent360_adapters (9 → 9)

Retained CliConfig, RUNS_ROUTE, RunApi, bootstrap, constants, incoming, observability, outgoing, slack

## agent360_application (62 → 62)

Retained Agent, AgentContext, AgentLoop, AgentOptions, AgentPolicy, AgentRegistration, AgentStrategy, ApiAdapter, Application, ApplicationConfig, ChatSurface, CliAdapter, ComponentInfo, ComponentKind, ComponentMetadata, Contract, Conversation, ConversationHistory, ConversationMessage, DeliveryRecord, DispatchResult, Effect, Error, Executor, Graph, GraphRun, GraphTask, IncomingEvent, Input, Invocation, JsonSchema, LongTermMemory, MemoryEntry, ModelProvider, Node, NotificationRoute, Result, RunnableApplication, RuntimeSettings, RuntimeUser, StepContext, StepOptions, SurfaceUser, Tool, ToolDefinition, ToolHistoryPolicy, Transition, Trigger, TriggeredWorkflow, TypedTask, TypedTool, VerifiedCaller, WorkflowOptions, execute, execute_report, execute_report_with_context, execute_with_trace, function_authoring, inferred_tool, named_tool, settings, tasks

## agent360_core (52 → 52)

Retained API_VERSION, AgentPhase, AgentProgress, ChildOutcome, ContentBlock, Continuation, DeliveryInput, DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink, Error, ExecutionControl, Executor, FanOutInput, FanOutItem, FanOutOptions, FanOutReport, FinishReason, GenerationOptions, Message, ModelProvider, ModelRequest, ModelResponse, ModelResult, Notification, NotificationConversation, ProgressSink, ProviderDescriptor, ProviderError, ProviderErrorKind, ReasoningCapabilities, ReasoningEffort, ResolvedNotification, Result, Role, RunEvent, RunRecord, RunStatus, RunStore, SCHEMA_VERSION, StopReason, Thinking, ThinkingLevel, TokenUsage, Tool, ToolChoice, ToolDefinition, TypedTool, platform, telemetry, unix_time_ms

## agent360_macros (6 → 6)

Retained agent, agent_registration, step, tool, typed_tool, workflow

## agent360_providers (27 → 27)

Retained AnthropicProvider, ApiKey, BedrockProvider, ContentBlock, EchoProvider, FinishReason, GeminiProvider, GenerationOptions, Message, ModelProvider, ModelRequest, ModelResponse, ModelResult, OpenAiProvider, ProviderDescriptor, ProviderError, ProviderErrorKind, Role, TokenUsage, ToolChoice, ToolDefinition, TransportConfig, anthropic, bedrock, gemini, openai, provider_fn

## agent360_runtime (2 → 2)

Retained Runtime, graph

## agent360_sdk (139 → 149)

Retained Agent, AgentContext, AgentLoop, AgentOptions, AgentPhase, AgentPolicy, AgentProgress, AgentRegistration, AgentStrategy, ApiAdapter, Application, ApplicationConfig, ApplicationDefinition, ChatSurface, ChildOutcome, CliAdapter, CliConfig, Component, ComponentCall, ComponentInfo, ComponentKind, ComponentMetadata, ContentBlock, Continuation, Contract, Conversation, ConversationHistory, ConversationMessage, DeliveryInput, DeliveryOutcome, DeliveryReceipt, DeliveryRecord, DeliveryRequest, DeliverySink, DispatchResult, Effect, Error, ExecutionControl, Executor, FanOutInput, FanOutItem, FanOutOptions, FanOutReport, FinishReason, GenerationOptions, Graph, GraphRun, GraphTask, IdentityPolicy, IncomingEvent, Input, Invocation, JsonSchema, LaunchApp, LaunchConfig, LaunchStore, LongTermMemory, MemoryEntry, MemoryRunStore, Message, ModelProvider, ModelRequest, ModelResponse, ModelResult, Node, Notification, NotificationConversation, NotificationRoute, PostgresStore, ProgressSink, ProviderDescriptor, ProviderError, ProviderErrorKind, RUNS_ROUTE, ReasoningCapabilities, ReasoningEffort, ResolvedNotification, Result, Role, RunApi, RunRecord, RunStatus, RunStore, RunnableApplication, RuntimeSettings, RuntimeUser, SlackAgent, SlackFixture, SqliteStore, StateStore, StepContext, StepHost, StepOptions, StopReason, StorageCapabilities, StorageServices, SurfaceUser, TaskOutcome, Thinking, ThinkingLevel, TokenUsage, Tool, ToolChoice, ToolDefinition, ToolHistoryPolicy, Transition, Trigger, TriggeredWorkflow, TypedTask, TypedTool, VerifiedCaller, VersionedState, WorkflowOptions, agent, agent_registration, api, api_requirement, authoring, bootstrap, cli, execute, execute_report, execute_report_with_context, execute_with_trace, function_authoring, incoming, inferred_tool, named_tool, observability, outgoing, schema, settings, slack, step, tasks, tool, typed_tool, unix_time_ms, workflow

Added AgentBuilder, ApiKey, ApplicationBuilder, BuiltAgent, Chat, Host, Model, RunHandle, WorkflowBuilder, prelude

## agent360_storage (3 → 3)

Retained MemoryRunStore, PostgresStore, SqliteStore

## SDK prelude

AgentBuilder, Anthropic, ApplicationBuilder, Bedrock, EchoProvider, Gemini, LongTermMemory, Model, OpenAI, Result, VerifiedCaller, WorkflowBuilder, step, tool, workflow
