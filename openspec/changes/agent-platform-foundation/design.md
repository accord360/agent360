# Final application architecture

## Ownership and dependencies

Core owns provider-neutral contracts, typed tools, Executor and storage traits.
Runtime owns lifecycle and bounded versioned graph execution using core contracts.
Application owns Agent/AgentLoop, Application/ApplicationConfig, named components,
triggered workflows, conversation/memory policy and dispatch. Agent policy is
stored on each registered Agent, with no independent policy registry.

Adapters own bootstrap plus incoming::api, incoming::cli and outgoing integrations.
Bootstrap resolves declared settings, chooses/injects storage, applies explicit
trusted identity/linking policy, validates application composition and chooses
CLI/API/demo mode. Transport modules own their listeners, WebSockets and clients.
SDK reexports the public APIs and macros; it has no bootstrap implementation folder.
Macros are implemented only in packages/macros, with application runtime helpers.
Packages do not depend on apps. Core and runtime exclude SDK/adapters/application
execution implementations from their normal dependency graphs.

## Execution and storage

Direct execution is unrecorded. Runtime lifecycle records queued/running/terminal
states and rejects duplicate run IDs before execution. Typed graphs have explicit
routes/parallel named joins/bounded loops and validated input/output contracts.
Versioned checkpoints preserve outputs/decisions, attempts, timestamps and release
references. Approval persists exact action and continuation, authorizes one decision
and resumes without replaying completed work. External effects require idempotency
or explicit reconciliation; no arbitrary exactly-once claim is made.

Memory, SQLite and PostgreSQL adapters implement versioned state; source workflow
code and credentials are not database configuration. Conversation, memory, identity,
execution and outbound-delivery scopes remain distinct. Canonical users and verified
surface links are application-scoped. Renamed applications do not silently inherit
other application identities. Long-term writes default off. Short-term tool history
preserves call/result pairs and explicit redaction/retention policy. Delegation uses
selected context and preserves authorship, bounded strategy and allowed targets.

## Authoring and hosting

GTM agents uses one application.rs configuration index and modular callable
annotated handlers. Function signatures infer schemas/contracts once. Agent model,
provider/tools/policy and workflow topology/effects/approval/bounds remain explicit.
Workflow functions are executable entries, not inferred durable Rust control flow.
Current graph-v2 and renamed environment/application boundaries are documented.
Compatible current runs reopen; old Sales IDs/checkpoints are not automatically migrated.

Channel enablement belongs to central bootstrap configuration. Agent policy grants
permission on enabled surfaces without starting transports or resolving credentials.
Enabled Slack connections validate surface/agent/trigger/policy ownership. The host
owns trusted caller verification and explicit member linking; surface IDs from a
request body never grant permission. Native HTTP verifies raw signatures/timestamps;
Socket Mode implements TLS, acknowledgment budgets, reconnect and redelivery handling.
Both share persisted acceptance, scoped deduplication, approvals and outbound Web API
delivery with rate limits and ambiguous-send reconciliation. Manifests omit secrets
and private instructions and use validated scoped public callbacks.

## Telemetry and acceptance

Core telemetry centralizes names. Caller-installed tracing/metrics record linked
outcomes/counts/durations without prompt, credential or raw caller-ID payloads.
Trace context resumes through checkpoints with fresh spans and the same valid trace.
Local protocol fixtures are distinct from live Slack acceptance. Current HTTP
messages/replies are verified; live interactive approval and Socket acceptance
remain tracked until dedicated user-assisted tests exist. Compose acceptance uses
an isolated API/database project and the same retained named volume across recreation.
No live stack or user volume is stopped or deleted by that acceptance test.
