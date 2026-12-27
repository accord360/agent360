# agent-sdk Specification

## Purpose

Let Rust developers configure one agent and reuse it for direct prompts,
scoped conversations and hosted applications through a small public interface.

## Requirements

### Requirement: Minimal standalone agent

The SDK SHALL expose a curated prelude and a fluent path to configure an
agent with a name, model and instructions and await a text response without
requiring an application registry, database, network listener or manual policy.

#### Scenario: First offline prompt
- **WHEN** a developer supplies a deterministic local model and a valid prompt
- **THEN** the agent returns text with no credentials or durable storage and a later standalone prompt receives no previous conversation history

#### Scenario: Invalid agent configuration
- **WHEN** the developer omits a model, sets a zero model-call limit or attaches duplicate tool names
- **THEN** construction fails before model inference or tool execution

### Requirement: Interchangeable model configuration

Developers SHALL configure a model ID, provider and inference options together
for OpenAI, Anthropic, Gemini, Bedrock and custom providers. Environment lookup
SHALL be explicit and credentials SHALL remain outside model-visible data.

#### Scenario: Switch providers
- **WHEN** a developer substitutes another compatible model handle
- **THEN** instructions, tool definitions and agent policies can be reused unchanged

#### Scenario: Missing configuration
- **WHEN** explicit environment lookup lacks a required credential
- **THEN** configuration fails without disclosing secrets or silently selecting another provider

### Requirement: Bounded asynchronous execution

The SDK SHALL support asynchronous calls over existing synchronous providers
without blocking the async executor. It SHALL preserve call limits, tool
validation, cancellation and deadline handling.

#### Scenario: Slow provider
- **WHEN** a synchronous provider waits during a prompt on a single-thread async runtime
- **THEN** an independent async timer can still run and a cancelled turn cannot start another tool call

### Requirement: Agent-owned conversation memory

Each agent SHALL configure short-term history and long-term memory independently.
Persistent memory SHALL use host-provided storage and verified caller scope.
Long-term reads and writes SHALL be disabled by default.

#### Scenario: Short-term chat
- **WHEN** two independent chats use an agent with a bounded history window
- **THEN** each sees only its own retained turns and trimming never splits a tool call from its result

#### Scenario: Persistent recall
- **WHEN** a verified caller resumes a conversation with long-term memory enabled
- **THEN** recall respects the application, caller, agent, retention and retrieval limits and writes occur only under the configured write policy

#### Scenario: Missing memory prerequisites
- **WHEN** a caller attempts persistent chat without verified identity or the required memory backend
- **THEN** the SDK rejects the operation before reading or writing memory

### Requirement: Reusable hosted agents and compatibility

Applications SHALL accept the same built agents, configure shared storage
and channels, and validate the registry before serving. Existing public
constructors, macros and explicit registration paths SHALL remain available.

#### Scenario: Host a previously standalone agent
- **WHEN** the host registers a built agent and enables Slack
- **THEN** the agent retains its instructions and tools and only receives Slack traffic when its policy permits that surface

#### Scenario: Existing consumer
- **WHEN** a downstream crate uses existing constructors and registration APIs
- **THEN** it compiles without source changes and preserves direct and recorded execution semantics

### Requirement: Host configuration and integrations

Developers SHALL configure storage, identity, channels, observability, schedules,
webhooks and notification delivery through the application declaration.
Local execution SHALL work without external services or implicit listeners.

#### Scenario: Persist and restart
- **WHEN** an application configures SQLite or PostgreSQL and reopens the same store
- **THEN** existing durable runs can be inspected and resumed under their original authorization rules

#### Scenario: Configure a channel and trigger
- **WHEN** a host enables a channel and binds a trigger to a workflow
- **THEN** startup validates the target and permissions and rejects unresolved references before accepting work

#### Scenario: Durable notification
- **WHEN** a scheduled or webhook workflow targets multiple recipients
- **THEN** the application retains per-recipient delivery identity, bounded concurrency and existing retry and reconciliation behavior

### Requirement: Concurrent session submission
The system SHALL serialize authorized sends by thread with explicit queue or reject behavior and scoped request keys.

#### Scenario: An accepted message is submitted again with the same key and content
- **WHEN** an accepted message is submitted again with the same key and content
- **THEN** both callers receive the same run identity and only one message is appended

### Requirement: Explicit named model profiles
The SDK SHALL support explicit project.rs selection of uniquely named profiles and agent references by name. Profiles SHALL support shared defaults and independent provider binding, model ID, thinking level, generation options, directional modality needs, token and call limits and optional advisory cost and latency preferences. Credentials SHALL remain external to declarations, diagnostics and snapshots.

#### Scenario: Reuse and specialize
- **WHEN** GTM and HR derive separate names from one configuration and HR changes its thinking level
- **THEN** GTM retains its options and agents sharing the HR name resolve the same HR configuration without shared mutable state

#### Scenario: Invalid registration
- **WHEN** a project duplicates a name, references an unselected profile or sets a zero call ceiling
- **THEN** construction identifies the offending reference or field before inference

### Requirement: Evidence and effective limits
The server SHALL validate the combined hard needs of agent, profile and request against policy, supported options, transport and exact capability evidence. Preferences SHALL neither establish support nor imply price or response time guarantees.

#### Scenario: Directional evidence
- **WHEN** an agent requires image output and only image input has passed tests
- **THEN** the profile is incompatible even if its author declares both directions

#### Scenario: Insufficient evidence
- **WHEN** a required operation has unknown, unsupported, preview, declared, failed or mismatched evidence, or only offline evidence where live verification is required
- **THEN** the server rejects the binding with an operation-specific reason before provider invocation

#### Scenario: Invalid settings
- **WHEN** thinking is unsupported or the requested output exceeds a hard token limit
- **THEN** the server rejects the configuration without silently changing the requested options

### Requirement: Compatible example migration
The SDK SHALL retain direct model authoring and the migrated GTM and HR project SHALL preserve its mode-specific behavior.

#### Scenario: Live Gemini
- **WHEN** the default Gemini path resolves both agents with reviewed call limits of eight
- **THEN** both use gemini-3.1-flash-lite with Minimal thinking, 1024 output tokens and four effective calls without configuration-time inference
- **AND** selecting another supported model ID does not inherit Minimal automatically

#### Scenario: Offline fixtures
- **WHEN** fixture mode runs without credentials
- **THEN** GTM and HR retain distinct deterministic fixture/gtm and fixture/hr behavior, a ceiling of eight and no live alternatives or network calls

### Requirement: Agent-owned typed tools
Agents SHALL attach typed functions, workflows and child agents as tools with descriptions, input and output schemas, scoped context and per-use permissions. Selecting an agent SHALL include its declared dependencies and source identities without duplicate project registration.

#### Scenario: GTM shares qualification
- **WHEN** the project selects GTM, HR and lead intake without standalone qualification or processor registrations
- **THEN** GTM and intake use the same qualification definition with distinct permissions, HR cannot invoke it and source inspection points to the original files

#### Scenario: Invalid composition
- **WHEN** a binding collides, a delegation cycle exists or definitions disagree on the same identity
- **THEN** construction fails before inference and identifies the conflicting owners

#### Scenario: Invalid tool boundary
- **WHEN** arguments or a result violate the published contract
- **THEN** invalid input prevents invocation and invalid output cannot become a successful receipt, model input or final answer

### Requirement: Unified generation
The SDK SHALL expose text generation, typed structured results and streams with common memory, identity, tool policy, stop conditions and usage limits. Final object success requires matching the declared schema and Rust type after processing.

#### Scenario: Typed result after tool use
- **WHEN** a caller requests a qualification object and the model uses a tool first
- **THEN** the validated final object and usage are available in both generation and streaming modes with no duplicate tool execution

#### Scenario: Unsupported combination
- **WHEN** provider evidence does not support the requested combination and no compatible explicit formatting stage exists
- **THEN** the request fails before inference or effects

#### Scenario: Malformed final response
- **WHEN** final output is incomplete, blocked or invalid
- **THEN** no typed success or successful history entry is published and committed effects remain recorded

### Requirement: Agent reference coverage
The SDK SHALL expose Rust equivalents for agent configuration, inspection, generation options, lifecycle callbacks, client tools, model and UI projections, networks, channels, voice, skills and scorers.

#### Scenario: Agent reference coverage
- **WHEN** a caller inspects an agent or invokes an optional capability
- **THEN** resolved declarations respect its scope and unconfigured integrations fail before effects

### Requirement: Execution configuration and inspection
The SDK SHALL resolve defaults, request context, metadata, instructions, model selection, provider options, scoped skills, memory and tool selection consistently before generation and streaming.

#### Scenario: Dynamic context and compatibility getters
- **WHEN** two tenants supply different validated contexts
- **THEN** descriptions, instructions, defaults, model, metadata and authorized lists match the resolved configuration for each tenant and compatibility entry points preserve identical permissions

#### Scenario: Stop condition, fallback and usage
- **WHEN** an eligible failure selects an approved fallback before visible output and a stop predicate subsequently fires
- **THEN** both attempts count toward usage, the stop callback runs once and no later tool or model starts

#### Scenario: Client tool and separate projections
- **WHEN** an authorized client answers a client-executed tool
- **THEN** the server validates the correlated answer once, applies model and UI projections independently and rejects unsolicited answers

#### Scenario: Network and extension boundaries
- **WHEN** a supervisor routes through an agent, workflow or skill or invokes voice, scoring or channel adapters
- **THEN** each delegate receives only its selected capabilities, returns a correlated typed result and cannot exceed the parent budget

#### Scenario: Streaming an object with a formatter
- **WHEN** a tool-enabled agent uses a separate formatter
- **THEN** partial objects remain provisional, formatting has no tools and final success requires schema validation after processing
