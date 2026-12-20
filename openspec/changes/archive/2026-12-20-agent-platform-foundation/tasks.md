# Tasks

## 1. Graph and registry foundation

- [x] 1.1 Add concurrent typed graph contracts, explicit routes, parallel named joins and bounded loops; test malformed data, ordering and stop rules.
- [x] 1.2 Add versioned state capability and resumable graph checkpoints with saved outputs/decisions; test replay avoidance and release mismatch.
- [x] 1.3 Add typed ApplicationConfig, workflow/tool/MCP registration and component task resolution through shared validation; test startup references and custom executor compatibility.
- [x] 1.4 Add packaged Python/model/agent/tool/nested-workflow tasks with validated JSON and Python timeout; run offline replacement examples.

## 2. Trigger and conversation dispatch

- [x] 2.1 Add named surfaces/triggers and target-aware triggered workflows, translation and event deduplication; test Sales Web/Slack and separate HR triggered workflows.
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
- [x] 5.5 Verify live ingress, interactive approval and actual Web API replies in both modes against a dedicated Slack test installation. Exercise Socket Mode reconnect and redelivery. Track this separately from fixture acceptance.
- [x] 5.6 Export agent Slack manifests and resolve per-agent Slack connections and application-and-agent environment namespaces. Verify authenticated previews, distinct manifests and connection isolation locally.
- [x] 5.7 Consolidate the current Rust API, private persistent PostgreSQL, one-shot demo and restricted optional Slack tunnel in root Compose. Verify the image build and profile configuration.
- [x] 5.8 Verify a recorded run survives recreating both Compose API and database containers on the same persistent volume. The earlier smoke was canceled; the final isolated acceptance now proves identical stored run/attempt/event data after replacing both containers, without touching the live stack or deleting volumes.

## 6. Reconciled architecture and final acceptance

- [x] 6.1 Verify agent-owned policy and bootstrap extraction with all dispatch/memory/delegation/strategy tests and acyclic package dependencies.
- [x] 6.2 Record isolated Compose API-and-database recreation with the same persistent volume and a harmless identifiable run; do not touch the live HTTP stack or delete volumes.

### Current live evidence and outstanding scope

On 2026-11-29 the current HTTP application accepted three real user Slack events
after the user's confirmed member ID was linked through the supported command.
Each matching GTM workflow succeeded and its GTM-authored reply was marked sent
by the Slack Web API client. Signed public URL verification and token/scope checks
also passed. No synthetic Slack message or reply was sent by the assistant.
This establishes normal current HTTP ingress/replies only. It does not prove
live interactive approval, Socket ingress/replies or live Socket reconnect/redelivery.
Task 5.5 remains unchecked until that credentialed acceptance is actually performed.
That acceptance retained HTTP Events and the existing tunnel. Subsequently, the
user explicitly selected Socket Mode while retaining ngrok. New lifecycle logs
and authenticated metrics now confirm a connected WebSocket, Slack hello readiness
and one active connection. The saved member link and PostgreSQL/ngrok containers
were verified unchanged after replacing only the API. No Slack test message was
sent; event/reply/approval/reconnect/redelivery acceptance remains unproved, so
task 5.5 remains unchecked. See docs/ACCEPTANCE.md for current observability evidence.

On 2026-12-19, the live Socket Mode test used an isolated SQLite database
and the offline GTM fixture with approvals enabled. Three real DM inputs each
recorded waiting_for_approval, approved and succeeded. The tester confirmed
threaded Slack replies. The first two replies requested a company name because
the fixture missed the natural phrasing and standalone follow-up. The third
input, "Qualify Acme: 12 seats and USD 600 monthly budget.", produced a
qualified lead with a USD 300 monthly estimate. This verifies Socket Mode
ingress, interactive approval and replies. Task 5.5 still requires live HTTP
interactive approval and live Socket Mode reconnect and redelivery.

On 2026-12-20, a temporary test build from 025d379 closed the live Slack
WebSocket after the first hello. The normal client detected closure, scheduled
a retry after 1,035 ms, opened another WebSocket and received a new hello
without a process restart. The test instrumentation was outside the repository.
Both restricted HTTP callback routes rejected unsigned POSTs with HTTP 401.
The temporary listener withheld the first acknowledgment after accepting the
RetryLabs DM. Slack delivered the same event at 03:59:58.852 UTC (retry 0)
and 04:00:02.196 UTC (retry 1). SQLite recorded one event delivery and one
workflow, which waited for approval, was approved and succeeded. Slack
confirmed reply delivery and the tester observed one final qualification
reply. The final HTTP test completed on 2026-12-20 with the Socket listener stopped.
The HttpLabs DM reached the signed Events endpoint at 04:11:39 UTC. The
interactivity endpoint accepted the approval at 04:11:45 UTC. Both returned
HTTP 200. SQLite recorded one workflow progressing from waiting_for_approval
to approved to succeeded. Slack confirmed final delivery at 04:11:46 UTC,
and the tester observed the qualified lead with a USD 300 monthly estimate.
This completes task 5.5 using live Slack transports and the fixture model.

Isolated Compose acceptance on 2026-11-29 passed using the finalized application
image and scripts/check-compose-persistence.py. Both container IDs changed, the
full run snapshot was identical, and the isolated named volume was retained after
removing its containers. This establishes container recreation, not production
failover or live-run migration. The working HTTP stack was not recreated.

The current opt-in PostgreSQL users/memory/approval continuation test also passed
against the isolated acceptance volume after recreation. Its temporary database
container was stopped; no live data or volume was altered.
