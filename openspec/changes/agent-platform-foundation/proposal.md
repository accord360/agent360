# Proposal

## Why

The application root currently registers only synchronous agents and executors.
The agreed platform direction needs typed graph workflows, explicit ingress and
conversation scope, and resumable state with approvals and portable storage.

## What Changes

- Add typed HarnessConfig alongside incremental registration, preserving optional custom executors.
- Add typed graph tasks, explicit routing, fan-out/join, bounded graph loops, packaged Python and component steps.
- Add named tools, workflows, MCP connection interfaces, chat surfaces, triggers and agent-specific bindings.
- Persist canonical application-scoped users and explicit verified surface-account links without owning authentication or business profiles.
- Add scoped conversations, ordered structured tool call/result history, developer-selected long-term writes, delegation and memory policy; share dispatch between Web/Slack/HTTP adapters.
- Add versioned execution checkpoints, decisions, approvals, effect reconciliation and SQLite/PostgreSQL adapters.
- Instrument implemented run/workflow/step/checkpoint/approval/dispatch paths with caller-installed tracing and low-cardinality metrics; centralize all names in core telemetry.rs.
- Extend offline examples and fault/restart tests. Keep code and credentials outside stored definitions.

## Capabilities

### New Capabilities

- `application-configuration`: validated one-place and incremental application composition.
- `workflow-graphs`: typed graph execution, routing, parallelism and bounded control flow.
- `event-dispatch`: named triggers, target-aware bindings, surfaces and HTTP/Slack boundaries.
- `conversation-memory`: caller-scoped history, agent authorship, delegation and memory policies.
- `execution-recovery`: versioned checkpoints, approvals, effects and portable state stores.

- `platform-observability`: payload-free structured traces, logs, metrics and centralized names.

### Modified Capabilities

None. The earlier uncommitted core and registry changes remain independent accepted slices.

## Impact

Extends the existing six shared packages and app adapters. SQLite and PostgreSQL
use maintained Rust drivers. Concurrency may require Send/Sync on public execution
interfaces. This is a source-breaking unpublished API evolution, not a promise of
production multi-tenant hosting. No commit, deployment or real external outreach.

Startup acceptance includes SDK-facing `start_api` and `start_cli`, automatic Axum
mounting and offline sales modes. The Slack adapter will offer two live ingress
modes in native Rust: Socket Mode over WebSocket and signed HTTP Events with
interactivity. A shared Rust Slack Web API client will post replies for either
ingress mode. Both use the same dispatch, verified surface identity, approval and
deduplication rules.

The Rust HTTP ingress is the baseline. The native Socket Mode client replaces
the Python Bolt companion and its local bridge. The offline fixture remains
credential-free. Real connectivity and outgoing replies require
separate verification against a dedicated Slack test installation.


Expose an authenticated Slack app manifest for each Slack-enabled agent through
the harness API. Resolve independently configured agent connections using
application-and-agent environment namespaces. Each Slack-enabled agent has its
own Slack app, credentials and inbound route. Keep credential resolution
and surface-account mapping separate from manifest export.
