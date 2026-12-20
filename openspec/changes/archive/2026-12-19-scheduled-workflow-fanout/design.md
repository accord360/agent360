# Design

## Context

See proposal.md for motivation. Cron already persists occurrence receipts and UTC
cursors in application dispatch. Nested workflows already carry parent and step
links, but derive one child identity per parent step. Repeating that call cannot
represent a dynamic audience. Runtime checkpoints currently wait on one child;
static parallel branches are defined when a workflow is authored.

Run cancellation and absolute deadlines already propagate through a root control
context. Failed runs can resume explicitly; cancelled runs cannot. Slack reply
delivery is tied to incoming conversations and is not a general outbound contract.
Workflow-lab currently also includes Python pricing examples; the new fixture
entry point must run without that environment.

## Goals / Non-Goals

**Goals:** Preserve normal run inspection and attempt history for each recipient;
make admission, delivery and join recovery independently testable; keep scheduler
identity distinct from recipient identity; prove behavior with deterministic local
storage and an offline sink.

**Non-Goals:** Distributed worker leases, exactly-once external effects, production
recipient discovery, business summary generation, live messaging, automatic failed
run retry policies or changes to the deployed GTM schedule.

## Decisions

### 1. Fan out to registered child workflows with bounded keyed inputs

Introduce a shared fan-out task/call that targets a registered workflow. Inputs
contain ordered items with unique nonempty keys and typed child inputs. Validate
the entire batch, target and input contracts before admitting children. Empty
batches complete with an empty report. Default maximum batch size is 128 and
concurrency is four; configuration must be positive and concurrency cannot exceed
the batch maximum. Applications can choose smaller limits.

A dedicated primitive provides enforceable bounds and durable membership. A loop
around existing nested calls would collide on child identities and obscure joins;
a static parallel graph cannot express a runtime recipient set.

### 2. Persist the plan before any child runs

Store an application-scoped plan keyed by parent run and step, including ordered
item keys, immutable inputs, target/release identity and allocated opaque child
IDs. Use compare-and-set to establish a single plan before child admission.
Recovery materializes missing children using the same IDs. Re-entering with a
different target, membership or payload is a conflict, not a new batch.

Children retain parent run/step links, root control, absolute deadline, trace and
scheduler service ownership. Recipients are payload addresses, never assumed
execution principals. Freeze the summary and recipient snapshot in completed
parent steps and the plan. Discovering new recipients affects future occurrences.
Persisting allocated IDs avoids ambiguous string concatenation and does not
require a new hashing dependency.

### 3. Release the parent and join all children

Extend shared task outcomes/checkpoints to represent waiting on a child set, with
serde defaults for added persisted fields. Represent this wait as paused with an
explicit child-wait reason; do not report approval unless an approval is pending.
The parent releases its worker. Application recovery runs children under a bounded
local pool; runtime remains independent of adapters and application crates.

An individual failure does not cancel admitted siblings. Once all children are
terminal, the join emits an ordered report of item keys, child IDs and outcomes.
The parent succeeds only when every child succeeds. A partial failure records a
failed parent attempt with the structured report retained alongside the error.
Extend the common outcome seam for structured failure output and migrate all
exhaustive callers. Successful parent steps and child attempts remain checkpointed.

Explicit failed-child retry durably records an authorized request and its child
attempt baseline before execution, resumes only that child and then reevaluates
the parent join. Recovery finishes an accepted request across child/join checkpoint
interruptions; a completed failed retry is not automatically attempted again. It does not regenerate the summary or replay successful siblings.
No background recovery automatically retries failed children. Reject retry if the
root was cancelled or its original deadline expired; never reset that deadline.
This failed-parent design avoids leaving a successful parent with a stale failure
report after a later child retry.

### 4. Register neutral delivery sinks and stable logical send identities

Core defines delivery request, receipt and outcome contracts; application registers
named sinks; SDK exposes authoring helpers; adapters implement protocol and storage.
A request includes an explicit opaque recipient, content, logical idempotency key
and execution control context. The key identifies child plus delivery step, not
an attempt. Reusing a key with different content or recipient is rejected.

Classify known retryable failures, permanent rejection and uncertain effects.
Explicit retries respect any retry-after bound. Uncertain sends require explicit
reconciliation before retry; cancellation cannot erase an effect already sent.
No general transport exactly-once guarantee is claimed.

The initial fixture sink stores captured receipts durably, deduplicates matching
keys and supports scripted known-safe failures. A crash after capture but before
the workflow checkpoint therefore returns the original receipt on recovery.
Actual Slack/email adapters and their permissions remain future work. Reusing
incoming Slack reply APIs now would entangle recipient resolution, credentials
and conversation state with the harness test.

### 5. Inspect and retry through scoped application surfaces

Expose SDK, CLI and API parent/child inspection and explicit failed-child retry.
The API uses a bounded child listing under a parent and a retry route under that
same parent. Check the persisted relationship, application and owner or explicitly
configured operator before reading or mutating. Scheduler-owned roots require an
authorized operator for interactive inspection; do not impersonate recipients or
allow arbitrary child-ID traversal. Existing root cancellation covers the entire
fan-out tree. Payloads remain in authorized storage rather than global metrics.

### 6. Prove the pipeline with a simulated daily digest

Add a separate workflow-lab fixture command: seed three explicit fixture users,
advance an injected UTC clock across a daily cron occurrence, prepare one basic
deterministic summary, fan out delivery workflows and inspect captured receipts.
No model is needed. The scenario can stop and reopen SQLite, script one delivery
failure, explicitly retry it and demonstrate unchanged successful receipt counts.
Repeated ticks and recovery must use existing cron deduplication. This is an
opt-in command, not a new continuously enabled deployment schedule.

### 7. Expose relational identities without splitting checkpoint commits

Keep versioned JSON checkpoints as the authoritative state interface, and maintain
SQL projections through database triggers in the same write transaction. Dedicated
`users.user_id`, `triggered_workflows.triggered_workflow_id` and
`workflow_runs.workflow_run_id` columns make the data queryable without adding an
application dependency to storage. Run IDs remain application-scoped, so the run
primary key combines application and workflow_run_id. `parent_run_id` is nullable
for roots and indexed with application. Generic state rows use `state_id`; the
PostgreSQL schema-version row uses `schema_id`. No SQL table has a bare `id` column.

Persist trigger registration identity per application, trigger, target and release;
reject changed definitions within the same release. New triggered roots and their
children retain this provenance. Historical checkpoints backfill their known IDs
and parent links; unknown historical trigger provenance stays nullable rather than
being invented. RuntimeUser emits user_id and reads legacy id; invocation context
emits parent_run_id and reads legacy parent_run. Internal graph Rust IDs remain
compatible. SQL projection updates and source writes must roll back together.

Migrate SQLite version 1 state into the named-ID table without losing revisions;
backfill projections transactionally. PostgreSQL serializes schema migration with
an advisory transaction lock and upgrades its schema row and state primary key.
These are portable local/server adapters, not an ORM or a second writable source
of execution truth. Direct SQL writes to projections are unsupported.

### 8. Export the configured Slack actions callback

HTTP manifests already include the interactivity route. Permit an optional public
HTTPS origin for Socket Mode settings and export that origin plus the shared
surface interactivity route. Keep Socket Mode event delivery enabled and omit its
HTTP event URL. With no origin, retain existing URL-free Socket Mode manifests.
The origin is host configuration, not a hardcoded tunnel address. This metadata
change does not send a message or add OAuth scopes; HTTP requests still require
configured signature verification and Socket Mode continues to carry its actions.

### 9. Local database client access

Publish the development PostgreSQL port only at 127.0.0.1, defaulting to 15432 with
AGENT360_COMPOSE_POSTGRES_PORT override. Container-to-container access stays on
postgres:5432. Attach PostgreSQL to a dedicated client bridge so Docker can
publish the loopback port while retaining the internal database network. Preserve the existing named volume and credentials when recreating
that service; reconnect the API afterwards. Isolated Compose acceptance tests omit
the host database port, preventing collisions with the developer's stack.

## Risks / Trade-offs

- Local concurrency bounds do not coordinate independent server processes →
  document single-process ownership and retain existing ambiguity safeguards.
- Effects can finish after cooperative cancellation → retain receipts and expose
  reconciliation; never claim rollback of external delivery.
- A large audience could overload storage → validate the whole bounded batch
  before admission and bound child listings and local execution.
- New enum variants affect source compatibility → migrate workspace consumers,
  document pre-1.0 source changes and test old checkpoint deserialization.
- A short root deadline limits manual retry → reject expired retries explicitly;
  configure a suitable fixture deadline without extending an existing run.

## Migration Plan

Add neutral contracts and compatible checkpoint defaults first, then application
planning/join/recovery and adapter surfaces. Preserve existing nested workflows,
cron receipts, Echo and GTM/HR behavior. Run memory and SQLite restart fixtures,
then required Rust checks and strict OpenSpec validation. Update development and
harness documentation, including stale cancellation statements in project context.

No storage reset or live schedule rollout is required. Roll back the opt-in example
by disabling its command/trigger before reverting code. Do not resume new fan-out
checkpoints with an older binary that does not understand their task outcomes;
retain stored state for a compatible release rather than deleting receipts.
