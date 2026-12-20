# Scheduled workflow fan-out

Agent360 can persist a bounded dynamic child batch inside a workflow. Cron uses
the existing application scheduler: each due occurrence admits one parent run.
The parent prepares its summary once, then creates one ordinary workflow child
per explicitly supplied recipient. The original digest adapter is offline; [conversation notifications](NOTIFICATIONS.md) add a separately configured live Slack path.

## Try the harness

From the repository root, use a fresh local SQLite path:

```sh
cargo run -p agent360-workflow-lab --locked -- digest /tmp/agent360-digest.sqlite
cargo run -p agent360-workflow-lab --locked -- digest-inspect /tmp/agent360-digest.sqlite
cargo run -p agent360-workflow-lab --locked -- digest-retry /tmp/agent360-digest.sqlite
```

The command uses a simulated UTC daily occurrence at Unix time zero. It does not
start a timer. The first command prepares a deterministic basic summary for
`test-alice`, `test-bob` and `test-carol`. Two children succeed and Bob's first send
fails safely, so the parent fails with an ordered child report in its join attempt.
The retry command resumes Bob, then the parent succeeds. Successful siblings keep
one capture each; Bob has two attempts and one captured successful delivery.
Repeated commands preserve the original cron occurrence, IDs and summary.

No Python setup, model key, Slack installation, email account or paid call is
needed. Output contains the parent, child outcomes and local capture records.
The example does not register a schedule in GTM/HR or discover workspace users.

## Author a batch

Register a child graph and a named `DeliverySink` using
`ApplicationConfig.delivery_sinks` or `Application::register_delivery_sink`.
Use `tasks::CallTask(ComponentCall::Delivery { sink })` for a delivery node with
`Effect::Idempotent`. Its input is `DeliveryInput { recipient, content }`.
Transport details remain inside the sink implementation in adapters.

A parent node uses `CallTask(ComponentCall::FanOut { workflow, options })`, with
`FanOutInput { items: Vec<FanOutItem { key, input }> }`. The child graph's input
contract validates each input. Keys must be unique and nonblank. All validation
runs before admission. Defaults are 128 children and four concurrent children;
positive configured bounds are required and concurrency cannot exceed the batch
maximum. An empty batch succeeds with an empty report. The workflow-lab library
contains a compiling example of this registration and graph composition.

Fan-out and delivery require durable workflow execution (`run_workflow` or
`enqueue_workflow`), not transient `execute_workflow`. Application maintenance
`resume_pending` executes admitted children and joins their outcomes. A parent
returns `Paused` with a `waiting_for_children` event and persisted child IDs while
waiting; it releases its execution worker. Approval waits remain distinct.

## Recovery and control

The application persists immutable item inputs, target/release, concurrency bounds
and allocated child IDs before enqueueing anything. A crash during admission
reuses those IDs and fills only missing children. Audience changes affect the
next occurrence. Changed inputs, versions or releases cannot replace a saved plan.

Each child retains its scheduler caller, parent links, root control and original
absolute deadline. Recipient addressing does not grant identity or permissions.
An individual failure does not stop siblings. The parent joins only after all
children are terminal and succeeds only when every child succeeded. The join's
failed attempt retains its structured report; `GraphRun.output` remains reserved
for successful graph output. Failed runs are not automatically retried without an accepted explicit retry request.
Retry requests persist their child attempt baseline, so interruption before execution
or after child success still completes the requested retry and parent join. A failed
retry is not repeatedly attempted by maintenance.

Root cancellation and deadline expiry stop pending work at cooperative boundaries.
Already completed delivery receipts remain recorded. Cancellation does not undo
an external effect. Failed-child retry rejects cancelled roots and expired original
deadlines; it cannot extend the root's time budget.

## Inspect and retry

The SDK exposes `inspect_run`, `child_runs(parent, caller, offset, limit)` and
`retry_child(parent, child, caller)`. Child pages require limits from 1 to 128.
Access is restricted to the root owner or `RuntimeSettings.operators`, with parent
relationship and application scope checks. Interactive access to scheduler-owned
runs normally requires an explicitly configured operator.

Shared application CLI commands:

```text
inspect <run-id>
children <parent-run-id> [offset] [limit]
retry-child <parent-run-id> <child-run-id>
```

Equivalent authenticated API routes:

```text
GET  /v1/runs/{run}
GET  /v1/runs/{run}/children?offset=0&limit=128
POST /v1/runs/{run}/children/{child}/retry
```

Retry adds an attempt to the eligible failed child and reevaluates the parent join.
Completed preparation steps and successful siblings are retained. Inspect each
child run for full step/attempt details. An unknown or unrelated child is rejected.

## Delivery safety and limitations

A logical send key contains the child run, delivery step and sink, excluding attempt
number. It binds immutable recipient and content. The fixture adapter persists
captures and returns the same receipt after capture-before-checkpoint interruption;
changing the payload under the same key is rejected. Script progress is persisted,
so reopening storage does not replay an already consumed scripted failure.

Outcomes distinguish delivered, known-safe retryable, rejected and uncertain.
Retryable failures respect `retry_at_unix_ms`; rejected sends cannot be blindly
retried. Uncertain sends require explicit operator reconciliation. The SDK offers
`inspect_delivery(key, caller)` for the revision and record, and
`reconcile_delivery(key, expected_revision, outcome, operator)` to record a verified
receipt or a verified safe-to-retry decision using compare-and-set. This is a
trusted operator decision, not an automatic uncertainty override. A sink-level
infrastructure error is recorded as uncertain rather than treated as safe to retry.

Sinks must durably deduplicate logical keys or explicitly classify an ambiguous
send as uncertain. The shared interface does not promise exactly-once effects for
arbitrary transports. The fixture sink sends nowhere; email adapters and automatic recipient discovery remain future work.
[NOTIFICATIONS.md](NOTIFICATIONS.md) covers the separate live Slack notification
adapter and transport-specific reconciliation.

Execution bounds and the maintenance/retry gate apply within one Application
process. There are no distributed worker leases. Independent processes must not
concurrently own the same run tree; CAS prevents stale checkpoint writes but does
not undo external effects. Very large audience discovery, business summary data,
non-UTC scheduling and automatic failed-child retry policies are outside this
initial implementation.

New `ComponentCall` and `TaskOutcome` variants require source updates for exhaustive
matches. Additional checkpoint fields use serde defaults, preserving old
non-fan-out checkpoints. New fan-out checkpoints require a compatible binary and
pinned workflow/release. Do not roll back by deleting stored receipts or replaying
new checkpoints with an older binary.

## Database tables and IDs

SQLite and PostgreSQL schema version 2 keep the CAS checkpoint state authoritative
and maintain these queryable tables atomically with each checkpoint write:

| Table | Identity column | Relevant links |
| --- | --- | --- |
| `users` | `user_id` | application and verified principal |
| `triggered_workflows` | `triggered_workflow_id` | application, trigger, target, workflow, release |
| `workflow_runs` | `workflow_run_id` | `parent_run_id`, `triggered_workflow_id`, `user_id`, event ID |
| `agent360_state` | `state_id` | unique scope/key, revision and canonical JSON |
| `agent360_schema` (PostgreSQL) | `schema_id` | schema version; SQLite uses `user_version` |

Use singular entity names for IDs, including `user_id` and
`triggered_workflow_id`; no application table has a bare `id` column. Workflow run
IDs retain application scope, so their primary key is `(application, workflow_run_id)`.
Root `parent_run_id` is null; each child points to its parent workflow run. New
triggered executions retain the registration ID and event ID, including through
child fan-out. Registrations remain stable within application/trigger/target/release;
changing a definition requires a new release. These are persisted metadata, not
serialized executable translation functions.

```sql
SELECT workflow_run_id, parent_run_id, triggered_workflow_id, status
FROM workflow_runs WHERE application = 'digest-lab';
```

On open, version 1 databases migrate and backfill existing users and workflow run
rows without changing checkpoint revisions or identities. Legacy `id` user fields
and `parent_run` invocation fields remain readable; new serialization emits
`user_id` and `parent_run_id`. Historical runs whose trigger registration was not
recorded retain nullable trigger provenance. Do not invent that attribution.
SQL projections are for inspection; writes must go through application/state APIs.
Old binaries cannot write the new schema: deploy the matching binary together
with migration, and retain a database backup for a full binary/schema rollback.
