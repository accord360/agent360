# Design

## Context

Build on the uncommitted core and registry slices, preserving their public paths
and examples. This umbrella tracks the full requested direction; unchecked tasks
are not implemented capabilities. Workflow code and credentials stay in app code
or configured secret services, not persisted definitions.

## Goals / Non-Goals

Deliver testable graph composition, common dispatch and restartable execution.
Do not claim untrusted-code sandboxing, distributed exactly-once effects or live
provider/Slack/PostgreSQL conformance without corresponding tests.

## Decisions

- Keep core contracts below runtime and SDK. Strengthen concurrent execution contracts explicitly where necessary.
- Use JSON at graph/external boundaries with Serde-validated typed tasks and graph input/output contracts.
- Use explicit routes and branch-name joins, bounded graph transitions, stored outputs/decisions and stable release IDs.
- Keep a versioned compare-and-swap state capability distinct from legacy run records; namespaces separate execution, conversations and memory.
- Persist approval action and continuation in one state transition. An in-progress effect after a crash requires reconciliation or an idempotent effect adapter.
- Keep verified caller identity out of public message payload authority. Surface linking requires explicit verified application action.
- Public MCP configuration is named `mcp_servers`; incremental registration uses `register_mcp_server`, with a sorted `mcp_servers()` accessor.
- Named MCP adapters expose a narrow tool invocation contract; protocol/network conformance is tested separately.

```mermaid
flowchart TD
    Config[Typed HarnessConfig or incremental registration] --> Root[Agent360Harness]
    HTTP[HTTP chat and SSE adapter] --> Dispatch[Verified trigger and surface dispatch]
    Slack[Slack adapter] --> Dispatch
    Cron[Cron and webhook ingress] --> Dispatch
    Dispatch --> Root
    Root --> Registry[Agents workflows tools MCP surfaces bindings]
    Root --> Graph[Typed graph engine]
    Graph --> Tasks[Rust Python model agent tool nested graph]
    Graph --> Runtime[Checkpoints approvals and ordered events]
    Runtime --> Stores[Memory SQLite PostgreSQL]
    Root --> Memory[Scoped conversation and long-term memory capability]
    Registry --> Core[Independent core contracts]
```

```mermaid
sequenceDiagram
    participant Adapter
    participant App
    participant Engine
    participant Store
    Adapter->>App: verified event and addressed agent
    App->>Store: resolve scoped conversation and deduplicate event
    App->>Engine: bound workflow and stable release
    Engine->>Store: checkpoint before and after step
    alt Approval required
        Engine->>Store: pending action and continuation atomically
        Engine-->>App: paused and worker released
        Adapter->>Engine: authorized decision after restart
        Engine->>Store: consume decision using compare-and-swap
    end
    Engine->>Store: outputs decisions attempts events
    Engine-->>App: result with authorship
    App-->>Adapter: messages and event cursor
```

## Constants and observability

Each package keeps its new shared constants in one appropriate constants module.
All observability span/event/metric names, attribute/tag/label keys and common
values are centralized exclusively in `packages/core/src/telemetry.rs`. Layers
reuse that module without reverse dependencies. Caller-installed tracing
subscribers and an optional telemetry sink receive counts, durations and outcomes;
default signals exclude bodies, prompts, arguments, credentials and raw user IDs.

## Risks / Trade-offs

- Process execution is not a security sandbox → configured trusted functions only, with explicit environment and limits.
- External effects cannot be atomically committed with arbitrary services → idempotency keys and explicit ambiguous-effect reconciliation.
- Local fixtures do not prove live external integrations → publish actual checks and pending conformance tasks.
- Broad scope → implement in dependency order and leave unfinished acceptance tasks unchecked.

## Identity and memory ownership

- Runtime persists minimal `RuntimeUser` records by `(application, verified host
  principal)`. The host/IdP still authenticates users and owns business profiles.
  Canonical runtime IDs accompany ingress/run/message/approval records where
  available; direct/local calls do not force user creation.
- `SurfaceUser` links use `(application, named surface, installation/workspace/
  account, external user ID)`. Trusted host code explicitly verifies and binds
  identities. Existing bindings cannot transfer through this API. There is no
  email/display-name matching or acceptance of identity asserted in request bodies.
- Surface-account identity links, surface-thread conversation mappings and
  trigger/agent workflow bindings are different records and operations. Cross-
  surface conversation linking remains explicit for the same verified caller.
- Short-term context is ordered `ConversationHistory`: messages and atomic
  `ToolExchange` call/result pairs. Budget trimming counts a pair as one item;
  agent policy controls argument/result retention and an optional redactor.
  A specialist's tool history is filtered by agent; delegation passes selected
  context rather than another agent's private memory. No trace dump or internal
  chain-of-thought is a memory source.
- Long-term writes default to off. Host code uses `remember`, or a workflow uses
  an explicit `ComponentCall::Remember` step at its chosen point, optionally after
  approval. `write_after_reply` is an explicit opt-in policy only. Memory namespaces
  and optional supplied services remain distinct from execution checkpoints even
  when adapters use the same database.

```mermaid
flowchart TD
    IdP[Host or IdP verifies principal] --> User[Application scoped RuntimeUser]
    External[Verified surface installation and external account] --> Link[Explicit SurfaceUser binding]
    Link --> User
    User --> Dispatch[Trigger and target dispatch]
    Dispatch --> Conversation[Caller scoped conversation and ordered history]
    Conversation --> Messages[Messages with target and actual author]
    Conversation --> Pairs[Atomic tool call and result pairs]
    Pairs --> Policy[Agent retention redaction and trimming policy]
    Policy --> Context[Selected short term context]
    Write[Developer selected persist step or host call] --> Memory[Caller and agent scoped long term memory]
    Checkpoint[Execution checkpoints] -. separate capability .-> Memory
```

## Startup and current implementation boundary

The SDK defines a generic `ApiAdapter` and `Agent360Harness::start_api`; the server
crate implements it with `ApiConfig`. This avoids SDK/server cycles. The server
starts Axum, recovers pending graph snapshots and mounts Web chat, committed-event
SSE/inspection, registered webhook ingress and configured Slack HTTP routes.
The same startup owns the native Socket Mode connection when selected. `start_cli(CliConfig)` supplies help, explicit named lists, direct
agent calls, tracked workflow/message calls and caller-scoped inspection/approval.
Both reuse application policy; host code supplies verified local/API identities.

The native Slack implementation replaces the interim Bolt companion and bridge.
The sales example retains a credential-free offline sink. A live Jarvis DM verified signed HTTP ingress and a threaded reply. Live
approvals, Socket Mode and reconnect/redelivery verification remain open.

### Slack adapter

Configure one live ingress mode per Slack installation. Both run in Rust inside
the application. Keep credential-free fixture mode available separately.

- **HTTP Events and interactivity:** Accept Slack callbacks over HTTPS. Verify
  the timestamp and raw-body HMAC with the signing secret before decoding JSON
  events or form-encoded interactive actions. Reject stale requests, handle the
  URL challenge and return a timely acknowledgment after accepting work.
- **Socket Mode:** Use the app-level token with `connections:write` to obtain a
  temporary WebSocket URL via `apps.connections.open`. Connect over TLS, verify
  installation scope, handle event and interaction envelopes, and acknowledge an
  accepted envelope using its `envelope_id`. Refresh connections on Slack
  disconnect notices and reconnect after transport failures with bounded
  backoff and jitter. Tie the connection lifetime to application startup and
  shutdown.
- **Outbound Slack Web API:** Both ingress modes use the installation's bot
  token with `chat:write` and a shared Rust client to post replies to the
  recorded channel and thread. Keep delivery state keyed to the logical reply.
  Honor Slack rate limits and `Retry-After`, classify API errors and reconcile
  ambiguous sends before retrying. Keep the offline sink for fixture mode.

The bot token identifies its workspace through Slack's authenticated Web API.
The sales example stores member links through a trusted local operator command.
The workspace and member identifiers are not startup environment settings.

Transport authentication precedes normalization. The shared acceptance path
resolves verified surface identities and authorizes interactive approvals. It
persists accepted work using durable storage in live deployments before
acknowledging, without waiting for model or workflow execution. Scope deduplication
to the app, surface and installation. Use logical event or action identity for
deduplication across retries and reconnects. Socket envelope IDs identify
acknowledgments. Duplicate approved actions acknowledge without applying a second
decision. Keep tokens, signing secrets and temporary WebSocket URLs out of
telemetry. Validate mode-specific configuration at startup.

### Application Slack connections and manifest export

The API adapter accepts a registry of named connections owned by one harness
application. Each Slack-enabled agent has its own Slack app. Attach it with
`SlackConnections::add_agent(agent, SlackConnection::new(surface, mode))`. The
adapter derives environment names from the application and agent keys, with
an explicit prefix override. It rejects collisions. Each connection has a
distinct registered Slack surface, scoped bot credential and verified workspace.
The state namespace is pinned to the discovered bot. A different bot needs a
new surface to avoid consuming prior connection state.

Each Slack connection delivers messages and approvals only to its owning agent.
Agents can use different ingress modes within one API process.

`GET /v1/agents/{agent}/slack/manifest` authenticates with the API identity
verifier and selects the requested agent's connection. The manifest uses the agent's display metadata, never private instructions. HTTP uses only the
configured HTTPS origin and known callback routes. Socket Mode omits callback
URLs. Both support bot DMs and approval interactions without channel-reading
scopes. Preview can generate either manifest before obtaining credentials.

Protocol references: [Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode/),
[Events API](https://docs.slack.dev/apis/events-api/),
[request verification](https://docs.slack.dev/authentication/verifying-requests-from-slack/),
and [Web API replies](https://docs.slack.dev/reference/methods/chat.postMessage/).

```mermaid
flowchart LR
    HTTP[Signed Slack HTTP Events and actions] --> Ingress[Rust HTTP ingress]
    Socket[Slack WebSocket envelopes] --> Client[Rust Socket Mode client]
    Ingress --> Shared[Shared acceptance identity and deduplication]
    Client --> Shared
    Shared --> Runtime[Workflow dispatch and approvals]
    Runtime --> Outbox[Recorded channel and thread reply]
    Outbox --> WebAPI[Rust Slack Web API client]
    WebAPI --> Slack[Slack channel or thread]
```

Implemented storage is versioned CAS snapshots in memory/SQLite/PostgreSQL, not a
distributed lease system. Pure/idempotent retries and explicit authorized effect
reconciliation are supported; arbitrary side effects are not exactly once. MCP
uses a supplied narrow tool interface. Python is packaged trusted code with version
pins, JSON validation and Unix process-group timeout, not a sandbox. Workflows and
shared services are registered from app code, not loaded as code from the database.
GPUI, cancellation, real providers and model-token streaming remain future work.
