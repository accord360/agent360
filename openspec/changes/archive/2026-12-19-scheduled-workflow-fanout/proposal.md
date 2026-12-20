# Proposal

## Why

The harness can trigger workflows from cron and call a single nested workflow,
but cannot yet materialize a dynamic recipient batch as independently
inspectable delivery child runs. We need to prove the complete scheduled-parent
and per-user-child execution path with a basic fixture digest, including failure,
restart and cancellation behavior.

## What Changes

- Reuse existing cron admission, occurrence deduplication and scheduler cursors.
- Add bounded dynamic workflow fan-out: snapshot keyed inputs before creating
  children, persist stable child identities, and release the parent worker while
  children run. Each recipient gets one ordinary workflow run.
- Add an app-registered, transport-independent outbound delivery contract. The
  initial adapter is an offline fixture sink with durable idempotency and scripted
  failures; credentials and future provider-specific delivery stay in adapters.
- Give each child independent attempts and delivery status. Keep the prepared
  summary and successful children during retry; make parent/child state inspectable.
  Partial delivery fails the parent join with a structured per-child report,
  while remaining admitted children continue. Explicit retry of a failed child
  can resume the join without regenerating the digest or resending successful siblings.
- Preserve root cancellation/deadline propagation, scoped identity and explicit
  reconciliation for ambiguous effects. Scheduler execution does not impersonate recipients.
- Add a deterministic daily-digest scenario in workflow-lab with a basic static
  summary, three explicit fixture users, a simulated UTC cron clock and local
  delivery capture. No live schedule, Slack/email send, new permission or paid
  model call is enabled by this test harness change.
- **BREAKING (pre-1.0 source)**: extend shared task outcomes/component calls for
  fan-out and structured failure data; migrate exhaustive workspace consumers and
  document additive persisted checkpoint fields and source migration.

- Persist trigger registrations with `triggered_workflow_id` and attach that ID,
  event provenance and `parent_run_id` to execution context. Add queryable SQL
  `users`, `triggered_workflows` and `workflow_runs` tables synchronized atomically
  with canonical checkpoints. Use entity-named primary IDs, including `user_id`
  and `workflow_run_id`, with preserving SQLite/PostgreSQL v1 migrations.
- Include the configured public actions URL in Socket Mode Slack manifest exports
  as well as HTTP exports, preserving the selected event transport.

- Publish the development Compose database on a configurable loopback-only port
  for VS Code access, retaining its existing volume and private credentials.

## Capabilities

### New Capabilities

- `outbound-delivery`: Registered sinks, explicit recipient addressing, stable
  delivery identities and classified outcomes independent of the provider.

### Modified Capabilities

- `workflow-graphs`: Bounded keyed child fan-out, waiting/join behavior and a
  cron-driven test workflow using the existing trigger path.
- `application-launcher`: Public Slack interactivity callback metadata for both transport modes.
- `execution-recovery`: Queryable SQL run/identity tables and named IDs, durable trigger registration, fan-out plans, per-child attempts/retry,
  structured failed-join reports and authorized parent/child inspection.

## Impact

Core owns neutral delivery DTOs/traits and task/call contracts. Application owns
registration, validated fan-out plans, keyed child admission, bounded local
recovery and join/retry authorization. Runtime owns checkpoints, waiting child
sets and structured attempt failures; it must not depend on adapters or apps.
Adapters own the fixture delivery sink and authorized inspection/retry surfaces;
SDK reexports the authoring APIs. Extend workflow-lab with a separate fixture
command path that does not require its Python pricing environment. Update docs
and offline tests, preserving GTM/HR, Echo and current cron/nested workflows.

This is a harness test feature. Real recipient discovery, business digest
sources, non-UTC/timezone scheduling, live Slack/email adapters, automatic failed
run retries and distributed scheduler/worker guarantees are outside this change.
The completed `run-cancellation-deadlines` change is a dependency; stale statements
in OpenSpec's project context that cancellation is deferred must be reconciled
when implementation documentation is updated. This scope includes the user-authorized database naming and Slack manifest additions.
