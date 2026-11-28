# Tasks

## 1. Graph and registry foundation

- [x] 1.1 Add concurrent typed graph contracts, explicit routes, parallel named joins and bounded loops; test malformed data, ordering and stop rules.
- [x] 1.2 Add versioned state capability and resumable graph checkpoints with saved outputs/decisions; test replay avoidance and release mismatch.
- [x] 1.3 Add typed HarnessConfig, workflow/tool/MCP registration and component task resolution through shared validation; test startup references and custom executor compatibility.
- [x] 1.4 Add packaged Python/model/agent/tool/nested-workflow tasks with validated JSON and Python timeout; run offline replacement examples.

## 2. Trigger and conversation dispatch

- [x] 2.1 Add named surfaces/triggers and target-aware bindings, translation and event deduplication; test Sales Web/Slack and separate HR bindings.
- [x] 2.2 Add verified caller-scoped conversations, target/author/delegation metadata and explicit surface-thread mapping; test isolation and selected-context delegation.
- [x] 2.3 Add shared HTTP chat/SSE/webhook, scheduling and mock Slack adapter paths; run local ingress and stream tests.
- [x] 2.4 Add agent policy for surfaces, allowed subagents, router/default/graph strategies and conversation memory selection; test disallowed routing and independent specialist turns.

- [x] 2.5 Add SDK `start_api`/`start_cli`, automatic configured API routes and optional scheduler maintenance, initial signed Slack HTTP ingress and interim Bolt Socket companion, and real terminal/local API checks.

## 3. Durable runtime and memory

- [x] 3.1 Add SQLite and PostgreSQL execution/state adapters with migrations and compare-and-swap; test SQLite reopen and live PostgreSQL when configured.
- [x] 3.2 Add atomic persisted approvals and continuation, authorized once-only decisions and ambiguous-effect reconciliation; prove restart and simulated effect behavior.
- [x] 3.3 Add app-provided conversation/long-term memory services, ordered structured tool call/result pairs with pair-preserving trimming and retention/redaction controls, and explicit selected-fact persistence with writes off by default; verify later-turn tool recall, no implicit long-term write, and agent/caller/checkpoint isolation across memory/SQLite/PostgreSQL capabilities.
- [x] 3.4 Persist canonical app-scoped runtime users and explicitly verified surface-account links keyed by app/surface/installation/external user; test reopen stability, conflicting-link rejection, independent installation/application scopes and canonical ingress/message/run/approval references.

## 4. Acceptance and examples

- [x] 4.0 Instrument implemented runtime and dispatch paths using centralized telemetry.rs names; test real signals and absence of message/caller payloads, preserving optional caller-installed backends.

- [x] 4.1 Update sales and focused graph/Python/recovery examples via public SDK APIs, with per-app safe .env.example templates and explicit environment loading; verify documented commands and root ownership.
- [x] 4.2 Run locked build, strict Clippy, complete tests/examples, strict OpenSpec validation and publish concrete remaining gaps without marking them done.

## Verification evidence and explicit limits

- Workspace locked build, formatting, strict Clippy, tests and original CLI demo are required final checks. Meaningful coverage includes per-attempt retry/reopen history, distinct retry tool pairs, supervisor instructions/authorship, queued restart, scoped identities, trace continuity, unauthorized approval, simulated external-effect reconciliation and terminal commands.
- Sales uses a deterministic fixture provider. Offline mode has a local reply sink, with one-shot, `start-api`, `start-cli` and Compose modes. Workflow lab runs Python/Rust parallel join, a bounded loop and SQLite approval across separate processes.
- Live PostgreSQL reopen/users/memory/approval acceptance was explicitly run against a disposable PostgreSQL 17 instance. The workspace default keeps that opt-in test ignored.
- Validate Mermaid diagrams separately from strict OpenSpec validation.
- Native WebSocket fixtures cover reconnect, envelope acknowledgment, acceptance timeout and graceful close. Signed HTTP fixtures cover the URL challenge, tampering, timestamp replay, duplicate event delivery and verified approval. Local Web API fixtures cover thread routing, rate limiting, durable deduplication and reconciliation across SQLite reopen.
- The fixture keeps its offline reply sink. Native live modes use the shared Rust Web API delivery queue. On 2026-11-28, a linked member sent a live Jarvis DM through the signed HTTP callback. The thread showed the Sales reply, and a read-only PostgreSQL check matched one successful `sales-flow` run to a Slack delivery marked `sent`. This verifies normal HTTP ingress and threaded Web API replies. Live HTTP approval, live Socket Mode with approval and replies, and live Socket reconnect and redelivery remain unverified. Full MCP protocol integration, distributed leases, production failover, cancellation, token streaming, real model providers and GPUI are outside this foundation.

## 5. Native Rust Slack adapter and live verification

- [x] 5.1 Implement a native Rust Socket Mode client, including credential validation, TLS connection setup, envelope acknowledgment, reconnect/backoff and graceful shutdown. Remove the Python Bolt companion, bridge endpoints and obsolete setup settings when the replacement is wired.
- [x] 5.2 Route Rust HTTP Events/interactivity and native Socket Mode through shared identity, dispatch, approval and durable deduplication. Add fixtures for signatures, replay, URL verification, acknowledgment deadlines, reconnect and duplicate deliveries.
- [x] 5.3 Implement native Rust Slack Web API replies for both modes. Preserve installation/channel/thread routing, track durable reply delivery, honor rate limits and cover ambiguous sends with fixtures.
- [x] 5.4 Update startup configuration, local examples and credential documentation for both live modes and the separate offline fixture. Run locked workspace checks.
- [ ] 5.5 Verify live ingress, interactive approval and actual Web API replies in both modes against a dedicated Slack test installation. Exercise Socket Mode reconnect and redelivery. Track this separately from fixture acceptance.
- [x] 5.6 Export agent Slack manifests and resolve per-agent Slack connections and application-and-agent environment namespaces. Verify authenticated previews, distinct manifests and connection isolation locally.
- [x] 5.7 Consolidate the current Rust API, private persistent PostgreSQL, one-shot demo and restricted optional Slack tunnel in root Compose. Verify the image build and profile configuration.
- [ ] 5.8 Verify a recorded run survives recreating the Compose API and database containers. The smoke run was canceled after the image build and database startup at the user's request to stop all containers.
