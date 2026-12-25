# Portable agent execution and comparison contracts

[Implementation order and ownership for all 47 families](../../../../docs/mastra/roadmap.md)

## Context

[Proposal](proposal.md) · [Research and evidence](../../../../docs/mastra/README.md) · [Capability matrix](../../../../docs/mastra/capabilities.csv)

The unit of comparison is an observable operation with preconditions, failure behavior and evidence. A documented method can have several behaviors. A single Agent360 primitive can cover several Mastra pages. The design follows [PRODUCT sections 7–8](../../../../docs/PRODUCT.md) and the existing agent execution, execution recovery, run control and public API specs. It adds narrower guarantees for the loop inside a graph step, stream cursors and evidence. The contracts below are proposals. Nothing in this document changes the running system.

## Goals / Non-Goals

- Preserve direct Rust use, one portable application definition, custom executors and synchronous adapters. Let projected client and Studio interfaces share authorization and error semantics.
- Enable crash recovery inside an agent loop, bounded observation and honest capability negotiation. Support safe degradation when a vendor lacks a feature.
- Keep protocols, gateways, data-plane workers and managed services replaceable. Vendor availability, matching JavaScript names, token-for-token model determinism and exactly-once external execution are outside these guarantees.

## Decisions

### 1. Keep ownership explicit

| Owner | Existing anchor | Proposed responsibility |
| --- | --- | --- |
| core | `ModelRequest`, `ContentBlock`, `Invocation`, `StateStore` | Stable identifiers, typed capability requirements, event envelope, effect classes and failure kinds. No SQL or transport types. |
| application | `Application`, `AgentLoop`, `AgentPolicy`, registry | Resolve versioned definitions, select authorized context, validate each model turn and produce the next command. |
| runtime | `GraphRun`, `Node`, `Effect`, `Transition` | Coordinate agent and workflow state machines, leases, timers, suspension, cancellation and transactional progress. |
| storage | memory, SQLite, PostgreSQL | Implement atomic commit, history reads, outbox, deduplication and compatibility checks. Advertise backend limits. |
| providers | `ModelProvider::complete` | Translate native requests, optional streaming and continuations. Report operation-specific capabilities and safe errors. |
| adapters | Axum, CLI, Slack, OTLP | Verify identity, map wire types, deliver effects and export diagnostics. Network credentials stay here. |
| SDK and macros | `AgentBuilder`, `ApplicationBuilder`, `Host`, `RunHandle` | Expose typed builders, ergonomic handles, compile-time schema checks and a small prelude. |
| Studio | server functions and gateway | Project only authorized state. Provide separate observe, resume, recover and fork actions with clear effect warnings. |
| managed services | future deployment target | Provision isolated execution, credentials, regions and metering. The host continues local work during a control-plane outage. |

A monolithic facade would couple every SDK consumer to optional stores and network clients. Use a composed host and domain traits instead. Preserve existing methods. Use generic typed builders at registration and validated type-erased descriptors at registry boundaries. Rust extension crates compile with the application. Separately deployed peers communicate over versioned protocols.

### 2. Give every verb one effect boundary

These signatures describe intent, with owned request types and fallible asynchronous operations. Names scoped to a proposed module avoid collisions with existing root exports.

| Proposed Rust call | Contract |
| --- | --- |
| `host.agents().start(StartTurn) -> Result<RunHandle>` | Validate release, grant, deadline, required capabilities and scoped idempotency key before committing admission. |
| `session.send(SendMessage) -> Result<RunId>` | Resolve authorized thread, then apply explicit busy policy of reject, queue or steer at the next safe boundary. |
| `handle.observe(After) -> Result<EventStream>` | Read-only ordered history and live tail. Uses a viewer-scoped handle. Closing the stream drops only that subscription. |
| `handle.resume(Revision, ResumeInput) -> Result<Snapshot>` | Accept typed waiting input or an authorized decision once. Bind to the exact pending request. |
| `workers.recover(Claim, Revision) -> Result<Recovery>` | Worker-only continuation from committed state. Never reinterpret an observer cursor as permission to run. |
| `handle.fork(CheckpointRef, ForkPolicy) -> Result<RunId>` | New identity, immutable parent, side effects disabled until explicitly authorized. |
| `host.adapters().require(CapabilitySet) -> Result<ResolvedAdapters>` | Resolve tested operations for the target release. Return unsupported, constrained or unknown before content leaves the host. |

Use distinct newtypes for tenant, principal, thread, run, release, attempt, call, version, fence and cursor. A handle carries a principal-bound scope, never a raw credential. Recheck permissions at every mutation and before emitting more data. An approval binds arguments, schema revision, expiry and reviewer authority. Argument changes invalidate the approval. Keep provider extensions opaque and versioned. Preserve typed stop reasons and retry classes internally. Return bounded public codes such as `Unsupported`, `Conflict`, `HistoryGap`, `ReconciliationRequired`, `IncompatibleCheckpoint` and `Cancelled`.

### 3. Persist an agent turn as smaller transitions than a graph step

[Mastra durable agents](https://mastra.ai/reference/agents/durable-agent) distinguish engine selection from stream publication. A reconnectable publisher alone cannot establish recovery. A graph node that retries an entire loop can repeat a tool invoked before the node completed. Use a common persisted journal with independent agent checkpoints, rather than another workflow engine.

1. Admit `(tenant, application, agent, request_key)` once. Store a canonical input digest and return the existing run for matching retries. Reject reuse with different data. A thread may span several runs. Record parent links, scoped references, pinned release, policy version, remaining budgets, deadline and schema version.
2. Claim a queued run under a monotonically increasing fence. Read the latest revision. Reject stale leases and stale revisions in the same transaction as each write. A worker that loses ownership stops issuing effects.
3. Persist model request identity and input references before contacting the provider. Persist complete normalized output, usage and any protected continuation before scheduling tools. Missing response after a paid request is an uncertain outcome. Record the unresolved attempt and apply only an explicit retry and budget policy. Never infer a completed call from streamed fragments.
4. Validate the complete batch, allowed tools, IDs, schemas and scopes before any invocation. Persist an intent per logical call using a stable key across attempts. Persist any approval requirement before waiting. Never serialize application closures, credentials or process-local futures.
5. Store each successful result and receipt independently. Commit state, event sequence, next runnable work and outbox entry atomically. Dispatch external I/O outside the transaction. Use a deduplicating consumer or an operator reconciliation record to cover the gap between remote acceptance and local commit.
6. On restart resolve the pinned release, verify control state and permissions and resume the first unfinished boundary. Completed results feed the next model turn once. Missing code or incompatible continuation blocks recovery with a safe reason. No silent upgrade to the latest release.

| Last durable observation | Allowed next action | Forbidden action |
| --- | --- | --- |
| No intent | Plan under a fresh claim | Issue an untracked effect |
| Pure invocation interrupted | Recompute within remaining budget | Double charge the same usage record |
| Idempotent operation has no receipt | Reconcile or resubmit with the original supported key | Generate a new key on retry |
| Ambiguous effect or unverified idempotence | Wait for verified receipt or authorized reconciliation | Automatically repeat the external operation |
| Result committed, next model call pending | Use the saved result | Invoke the tool again |
| Suspended or approval pending | Validate typed input and expected revision | Treat reconnect or lease expiry as approval |
| Cancelled or deadline expired | Keep terminal state and reconcile late receipts separately | Start another action or erase completed effects |

Use the existing effect vocabulary as a starting point. Graph recovery tests cover step-level ambiguity. A custom executor without a resumable turn protocol can claim only its actual checkpoint boundaries. Memory-only stores must reject durable admission. SQLite can serve a single-host profile once validated. Multi-worker execution needs verified fencing, atomic admission and restart behavior on a persistent backend.

### 4. Separate journal, live output and observability

A committed event has a schema version, scoped run ID, monotone sequence, attempt, kind, occurrence time and an authorized payload reference. Subscribe at an observed high-water mark, catch up from the journal and reconcile live wakeups with another journal read. Dedupe by run and sequence. A gap yields a typed response with the earliest authorized sequence and snapshot reference. Bound per-viewer buffers and disconnect slow readers with a resumable cursor.

Model deltas and progress are transient by default. A streaming adapter must assemble interleaved tool arguments by call ID, reject malformed terminal chunks and stop publication on cancellation. Durable replay of model text requires explicit content retention and a separate permission. A stream disconnect never cancels work. An explicit cancel propagates cooperatively and cannot undo a remote effect. Victoria services remain optional diagnostics. Missing telemetry does not change execution truth.

For transport review, reserve separate versioned command and read resources. A proposed `POST /v1/agent-runs` returns an opaque run ID and revision, a read-only events resource accepts a cursor, and typed commands carry the expected revision and request key. Keep recovery on a worker credential boundary. Preserve existing routes until compatibility tests cover SDK, HTTP, CLI and Studio. Do not implement the reference route list verbatim.

### 5. Extend by operation and role

A capability key includes domain, operation, adapter version, target model or backend and protocol version. Record input/output schema revisions, constraints, supported cancellation and persistence, authority requirements and evidence kind. An offline protocol test can verify request construction. A live test must independently verify the vendor operation. Persist unknown, unsupported and preview separately. A listed vendor, compatible API spelling or successful chat never proves tool, image, embedding or voice support.

| Family | Proposed boundary and failure test |
| --- | --- |
| Models, processors, classifiers | `ModelAdapter`, `StreamingModel`, ordered `Processor` and `Classifier` traits. Preserve system and user separation. Reject unsupported options before I/O, deny unsafe tool batches and fail closed on classifier abstention when required. |
| Sessions, agents and workflows | `Session`, `Supervisor`, typed `WorkflowBuilder`, immutable `VersionedPlan`. Child runs inherit smaller budgets. Test cycle rejection, ordered joins, persisted timers and branching from an immutable parent. |
| Storage, memory and knowledge | Separate journal, conversation, artifact, search and vector traits. Bind tenant and document ACLs before search. Preserve source revisions and citation IDs. Test revocation between ingestion and retrieval, clone deletion and mismatched embedding dimensions. |
| Signals, channels and protocols | `Inbox`, `Channel`, `ProtocolPeer`, `Connections`. Authenticate ingress and bind the reply origin. Verify redelivery, credential rotation and distinct MCP client/server, ACP and A2A handshakes. |
| Skills, coding, workspace, browser and voice | Signed resource manifests, scoped mounts, isolated jobs and cancellable media sessions. Deny ungranted inputs, network and external actions. Treat human review as separate from runtime tool approval. |
| Evaluation and measurement | Immutable dataset revisions, trace views, scorer versions and idempotent result keys. Compare two releases against identical cases. Distinguish skipped, failed and unscorable outcomes. Bill usage once. |
| Authoring, servers and operations | Compile typed projects to artifacts. Validate draft generation, route permissions, release rollback, regional isolation and restore. Host a single application definition across local, self-hosted and managed deployments. |

### 6. Sequence by evidence

The phase numbers match the product roadmap. Start the conformance vocabulary in phase 1 and use it to qualify later work. Each slice needs a separate implementation decision.

| Phase | Vertical slice | Exit evidence |
| --- | --- | --- |
| 1 | Existing prompt and tool flow plus real model deltas, typed cancellation and read-only reconnect | Split/malformed call fixtures, reconnect with zero dispatch, compile-tested existing SDK examples |
| 2 | Durable tool-using turn inside a graph with SQL recovery, outbox and fenced worker | Process death at each transition, two-worker race, one receipt, no repeated approvals, bounded reconciliation |
| 3 | Portable API and Studio, scoped channels, scheduling, delegation and remote peers | Same artifact across two hosts, no cross-scope reads, scheduled delivery deduped after restart |
| 4 | Release artifacts and managed operations | Promotion and rollback with pinned active work, backup restore, usage accounting and offline local execution |
| 5 | Knowledge, evaluation, skills and isolated execution | Revoked document excluded, reproducible scorer results, scoped sandbox and browser fixtures, media cancellation |
| 6 | Managed customer infrastructure and identity federation | Policy revocation, tenant isolation and disconnected upgrade rehearsal |

## Risks / Trade-offs

- Persisted model state increases privacy and storage cost. Store protected references with deletion, access audit and provider-specific expiry. Use synthetic fixtures for fault tests.
- An outbox cannot force an arbitrary service to deduplicate. Publish each adapter’s actual guarantee and make unresolved effects visible.
- A long tail of integration names can obscure high-risk gaps. Prioritize operation contracts and representative implementations. Keep legacy names in migration notes and isolate experimental behavior behind explicit opt-in.
- Documentation drift can change counts and titles. Retain source hashes, diff canonical URL sets, review lifecycle labels and record evidence versions separately.

## Migration Plan

Start with additive descriptors and read-only views. Introduce versioned journal tables and compatibility readers alongside existing graph records. Mark older records as graph-only. Enable new durable turns per host only after fault tests. Roll back by disabling admission, draining compatible workers and retaining readers for pinned work. Never downgrade an in-flight checkpoint or manufacture historical events.

## Open Questions

Choose retention and regional defaults, first live gateway and sandbox integrations, supported backend versions, managed isolation model and commercial boundaries during the relevant product decisions. This proposal commits to no vendor, dates or stable wire version.
