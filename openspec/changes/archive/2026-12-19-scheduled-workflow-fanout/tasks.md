# Tasks

## 1. Shared contracts and compatibility

- [x] 1.1 Add provider-independent fan-out input/report, child-wait and structured failure outcomes in core; migrate exhaustive workspace consumers and verify core contract tests plus workspace compilation.
- [x] 1.2 Add compatible persisted child-set/wait fields and retain old single-child semantics; verify deserialization of pre-change nested-workflow and approval checkpoints.
- [x] 1.3 Define delivery request, receipt, classified failures and controlled sink contracts; expose SDK authoring APIs and document source migration with compile-checked examples.

## 2. Durable child planning and execution

- [x] 2.1 Register and validate fan-out workflow targets and batch/concurrency settings; test duplicate/empty keys, invalid inputs, oversized batches and zero children before any effect.
- [x] 2.2 Persist immutable application-scoped plans before child admission with stable IDs and pinned inputs/releases; test partial admission restart, conflicting replay and frozen audience membership.
- [x] 2.3 Materialize ordinary linked child runs under bounded local execution, retaining scheduler identity and root control; use synchronized tests to prove concurrency limits and parent-worker release.
- [x] 2.4 Implement child waiting and all-terminal joins with ordered structured reports; test all-success, partial failure with continuing siblings, and child waits distinct from approvals.
- [x] 2.5 Integrate cancellation/deadline recovery for queued and active children; test root cancellation, original deadline expiry, retained completed effects and refusal to restart stopped roots.
- [x] 2.6 Document fan-out authoring, default bounds and single-process execution limits; verify documented examples against focused application/runtime tests.

## 3. Delivery registration and fixture adapter

- [x] 3.1 Add named sink registration and delivery calls through application/core boundaries; test unknown sinks, missing recipients and preservation of scheduler versus recipient identity.
- [x] 3.2 Implement a durable fixture sink with stable logical send keys, matching-request receipt reuse and conflict rejection; test memory and reopened SQLite capture-before-checkpoint recovery.
- [x] 3.3 Support scripted retryable, rejected and uncertain fixture outcomes with retry-after and reconciliation gates; test safe retry, blocked premature retry and no blind resend after uncertainty.
- [x] 3.4 Document delivery semantics, fixture capture inspection and future live-adapter responsibilities; verify the fixture requires no credentials or external transport client.

## 4. Inspection and explicit retry

- [x] 4.1 Add bounded parent-child inspection in SDK, CLI and API with root owner/operator and relationship checks; test scheduler-owned access, cross-application denial and unrelated child IDs.
- [x] 4.2 Add durable explicit eligible failed-child retry requests and parent join reevaluation; test that completed summary steps and successful siblings retain their attempts and receipts, failed children gain an attempt and recovery never auto-retries them.
- [x] 4.3 Reject retry for cancelled/expired roots and unresolved delivery uncertainty; document retry routes/commands and verify local adapter fixtures exercise success and authorization failures.

## 5. Cron-driven harness scenario

- [x] 5.1 Add a workflow-lab fixture command independent of Python setup, with three explicit test recipients, one deterministic basic summary and a simulated daily UTC cron trigger; verify cron-to-parent-to-delivery-child execution with only local captures.
- [x] 5.2 Add end-to-end memory and reopened SQLite scenarios covering repeated ticks, cursor restart, partial admission, partial delivery failure, explicit child retry and next-occurrence audience changes; assert stable run IDs and unchanged successful receipt counts.
- [x] 5.3 Document exact fixture commands, expected run tree and local receipts, plus test-only scheduling and unsupported production guarantees; reconcile stale cancellation claims in OpenSpec project context and verify commands as written.

## 6. Database identities and persistence

- [x] 6.1 Persist stable triggered workflow registrations and attach provenance to roots/children; verify registration identity survives restart and definitions cannot change within a pinned release.
- [x] 6.2 Add named primary IDs and transactional SQL users/triggered_workflows/workflow_runs projections with indexed parent_run_id; verify SQLite and disposable PostgreSQL v1 upgrades, source/projection atomicity and preserved revisions.
- [x] 6.3 Emit user_id and parent_run_id with legacy deserialization compatibility, update callers and document queryable tables and migration limits; verify canonical-user links survive legacy records and existing run-control tests pass.

## 7. Slack manifest callback

- [x] 7.1 Support optional Socket Mode public-origin configuration and include the actions endpoint in generated manifests; verify exact callback route and transport preservation with local manifest fixtures.
- [x] 7.2 Document callback settings and verify the generated manifest uses the user-provided public origin without new scopes or unsolicited sends; report deployed endpoint versus local verification accurately.

- [x] 7.3 Publish the development database on an overridable loopback-only port and document VS Code connection settings; verify host authentication and retained database volume while keeping isolated Compose tests independent.

## 8. Integration verification

- [x] 8.1 Run formatting/checking, strict all-target Clippy and workspace tests using the repository's locked commands and pre-commit hook; preserve Echo demo, existing cron/nested workflows, GTM/HR and run-control regression behavior.
- [x] 8.2 Run strict change and all-artifact OpenSpec validation, inspect the final diff for unintended live schedules or credentials, and record actual verification results and remaining limitations without sending external messages or making paid model calls.
