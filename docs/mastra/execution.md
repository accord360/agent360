# Recoverable Rust execution

## Adapter evidence

The host registers public identifiers, limits and tested operation records with
`agent360_sdk::evidence::Catalog`. Give a caller only the binding set authorized
for that principal. Call `require` before building a request. Evidence belongs
to one role, version, target, protocol and environment. A failed retest removes
verified support for that binding. Use operator-approved suite names and IDs,
never credentials, URLs or user content. The host owns evidence and grants.
Live vendor tests remain separate from offline protocol evidence.

Run `cargo run --locked -p agent360-sdk --example adapter_evidence`.

## Observation

Use `RunHandle::observe(None)` or GET `/v1/runs/{run}/observation`. Repeat with
the returned cursor in the `x-agent360-cursor` request header (serialized JSON).
A page holds up to 64 ordered execution transitions. The observation window
covers the latest 256, independent of the full graph history. A history gap
returns the current authorized status and a cursor at the high-water mark.
Refresh through `inspect()` or GET `/v1/runs/{run}` before polling again.
The cursor identifies a location and grants no authority. Every page rechecks
the reader. Model deltas and progress are transient and cannot be reconstructed.
Dropping a poll has no effect on generation. Existing SSE routes remain available.

## Plans and durable turns

Call `WorkflowBuilder::compile()` to inspect the same structural plan the
runtime persists at admission. A change in edges, joins, step versions,
declared types, nested references, built-in parameters or review policy
blocks resume. Bump the release for closure or nested implementation changes
because Rust closures and type names cannot describe implementation changes.
Old records retain the original graph-version checks.

Use `agent360_sdk::durable::Queue::open` with a verified scope and live policy.
`StateStore::capabilities()` requires a persistent SQLite file or PostgreSQL
and fenced revisions. Keep database and worker clocks synchronized. The
authenticated host supplies stable request IDs, immutable protected input
and receipt references, current grant checks, a release and policy revision.
Do not put model text, credentials or raw arguments into these identifiers.
An admission includes a maximum of 1024 actions. The queue writes a single
SQL snapshot containing the ordered journal, action, allowance and receipts.
The checked revision changes on each claim. Database time gates lease writes.

Claim by run ID and call `recover` for one model, tool or delivery operation.
The application callback resolves protected references, validates typed
outputs and chooses the next operation. Use the existing tool registry for
authorization. Store the returned reference before returning from the callback.
The worker protocol is opt-in. Ordinary prompts and arbitrary graph tasks
retain their existing boundaries. A crash after an intent requires operator
reconciliation with a verified receipt after lease expiry. There is no
automatic retry of an uncertain external write. A process already performing
I/O cannot be forcibly stopped. An approved child fork still requires a fresh
decision for each new effect. Cancelled turns stay terminal.

A subscriber polls at most 64 committed metadata entries. Acknowledge the
last processed sequence, then reopen the same authorized subscriber ID to
catch up after lost wakeups. No polling method runs a task.

Upgrade readers before enabling queue admission. Stop new admissions and
drain claimed work before rollback. Keep the matching release available for
suspended work. Back up a quiescent, checkpointed SQLite database or use
PostgreSQL consistent snapshots together with referenced content. Restore
offline, verify release and policy, then reconcile ambiguous intents before
starting workers. Never point competing releases at incompatible formats.

## Scheduling and signals

`Application::enqueue_due` accepts an explicit cron schedule, named timezone
and host-pinned UTC transition table (seconds east of UTC). Include the
initial offset before the first tick and refresh rules through a new schedule
identity. Each repeated hour has two distinct UTC identities. Catch-up admits
up to 64 occurrences per batch. Skip considers only the current second.
Retry pending outbox entries with their original IDs after interruption.
Use one scheduler mode per trigger. Existing `tick` remains UTC.

`triggers::Inbox` takes a verified source and a live tenant and target policy.
Signal IDs are scoped to the source and target. Identical retries return the
saved acknowledgement. Changed references conflict. The host owns payload
retention and wakes consumers only after the inbox write commits.

For reproducible examples see `packages/runtime/tests/durable.rs` and
`packages/sdk/tests/triggers.rs`. Run `cargo test --locked -p agent360-runtime
--test durable` for the process-death and backup fixtures. The ignored
PostgreSQL case requires a fresh disposable `AGENT360_TEST_POSTGRES`.

## Reviewed workflows

The opt-in [SDK example](../../packages/sdk/examples/workflows.rs) passes one field into a child, validates its update and preserves a parent-only value. Run it alongside the offline native agent, tool, review and parallel join fixture.

```sh
cargo run --locked -p agent360-sdk --example workflows
cargo test --locked -p agent360-sdk --test workflows
cargo test --locked -p agent360-adapters --test workflows
```

Create one `agent360_sdk::workflows::Engine` per application and deployment trust boundary. Supply a persistent fenced store, stable application ID, immutable release and a deny-by-default policy. The application ID must distinguish tenants, workspaces and environments sharing a store. The example uses memory and a single development identity. In a server, derive the subject from the deployment's identity verifier. Never trust a submitted subject or use a fixture verifier outside tests.

Bind trusted handlers with `Binding::typed` or `Binding::new`. Use `Binding::graph` for a registered native graph. It runs under the original caller with a bounded deadline and a deterministic native execution ID. Model and tool effects are conservatively treated as external work. Keep interactive questions in the enclosing definition. Version handlers whenever behavior changes. A pinned release, schemas, purity, binding versions and runner version are rechecked before continuation.

Publish a reviewed batch with `Engine::publish` or POST `/v1/workflows/definitions`. A batch can list a parent before its child. Only registered names resolve. Existing runs retain their plan. Restrict publication to trusted reviewers. Separate publication, definition reading, start, execution, step visibility, observation, reply, replay and schedule rights. An operator who can install schedules can choose a system identity, so reserve installation for trusted host code.

### Execution and reconnect

Merge `agent360_sdk::api::http::workflows::router(engine.clone(), verifier.clone())` with the application router behind the same transport, authentication and request limits. Use a unique run ID for POST `/v1/workflows/runs`. GET the run path for a snapshot. POST an opaque path, revision and typed value to its `/answer` endpoint. A stale reply fails. A terminal or waiting result can be inspected without driving work. The `/cancel`, `/resume` and `/replay` operations recheck authority.

```sh
curl --fail --no-buffer -H "Authorization: Bearer $TOKEN" \
  "$BASE/v1/workflows/runs/example/events"
# Reconnect using the exact last id emitted by this run.
curl --fail --no-buffer -H "Authorization: Bearer $TOKEN" \
  -H 'Last-Event-ID: example:7' "$BASE/v1/workflows/runs/example/events"
```

Each page includes the current authorized snapshot. A gap replaces local history with that snapshot at its high-water mark. Reconnect after answering a wait. Only the most recent 256 events are retained and pages contain up to 64. Live progress is local to the serving engine and drops after 16 pending updates per connection. It never enters stored history. Send only safe progress data. A disconnected stream cannot cancel or start execution.

### Routes, retries and investigation

In [the executable SDK cases](../../packages/sdk/tests/workflows.rs), `selected_paths_retry_once_and_fork_without_mutation` selects both matching paths, retries each pure operation once and recomputes the chosen index in a separate lineage. Use `always` for unconditional parallel branches and `selections` for declaration order. A missing predicate input is an error. A zero-match branch returns an empty object. Ordered overwrite requires explicit field names. Foreach iterations cannot mutate shared state. Use an explicit downstream reduction.

Return `Outcome::Retry` only for safe preflight retries. A step budget overrides the workflow budget, including zero. For a pure call, `on_failure` can supply a validated output after a permanent failure or budget exhaustion. Route that output using a subsequent branch. Notifications run after commit and should be short and idempotent by run and event sequence. External effects persist intent first. Stop on uncertainty and reconcile against the downstream receipt before taking operator action.

Pass the source revision, exact path, new ID, input and optional projected state to `Engine::replay`. Input changes are accepted where the schema can be resolved. Supply optional `prior_outputs` keyed by exact occurrence path for earlier, stateless pure calls in the same sequence. Values must match the bound output schema. Replacing a result invalidates later steps and adds an override event. Reviews and effect receipts cannot be supplied as prior results. No external call runs inside a fork. Reviews require fresh replies. Inspect the parent tuple for lineage. Preserve the source until the investigation is complete.

### Worker and schedule operations

Run `agent360_sdk::api::http::workflows::supervise` in a host task with an explicit schedule ID allowlist, verified worker, polling interval, shutdown watch receiver and metrics callback. Grant Recover on the application scope and Tick on each schedule. Each pass considers up to 32 due runs and one occurrence per named schedule. The callback counts successful operations and errors. The schedule subject handles execution. A stop signal drains the current pass. Recovery currently enumerates the application scope, so benchmark the active and retained run population before deployment. A synchronous binding must cooperate with its deadline. The claim lasts at most 60 seconds.

Install a named `Agenda` using `install_schedule`. Pin timezone offsets, the missed-tick policy and optional end time. Use a future time to rearm a completed one-off. Pausing leaves manual runs available. In Studio, open Workflows and select **View runtime schedules** to pause, resume or page through occurrences. The API uses `/v1/admin/schedules` and the schedule ID. An occurrence ID distinguishes dispatch from completion. Refresh status before assuming an effect succeeded.

| Runtime | Local evidence | Deployment boundary |
|---|---|---|
| Native | Timer reopen, competing workers, deadline, late result after cancellation, nested waits and effect uncertainty | Requires a fenced persistent store for restart |
| Synthetic synchronous runner | Same timer and cancellation suite, missing capability and unavailable runner checks | Test adapter only |
| Temporal and Inngest | No vendor qualification | No live support claim |

The records use a separate versioned application namespace. Roll out compatible readers before enabling admissions. For rollback, pause schedules and new starts, drain pinned runs on compatible workers and retain all checkpoints. Unknown formats must fail closed. Test PostgreSQL recovery with a fresh disposable `AGENT360_TEST_POSTGRES` database and `cargo test --locked -p agent360-sdk --test workflows -- --ignored`. Keep this separate from live rollout verification.
