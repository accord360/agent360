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
