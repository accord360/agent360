# Tasks

## 1. P0 — Baseline and state (G1)

- [x] 1.1 Build an offline workflow fixture with typed mapping, nested tool and agent calls, a parallel join and review. Assert identical visible results on memory and reopened SQLite and record the Rust command in docs/mastra/execution.md.
- [x] 1.2 Add schema and field projections to graph compilation. Reject invalid defaults and conflicting parallel writes before any mock call. Exercise replacement, patch and immediate reads.
- [x] 1.3 Commit validated state patches with outcomes. Test reversed completion order, child projection, bad patches and restart on memory, SQLite and disposable PostgreSQL.
- [x] 1.4 Document G1 with a runnable SDK example and verify its final state and the absence of hidden child fields.

## 2. P0 — Waits and results (G2, G3)

- [x] 2.1 Persist path-scoped requests with typed answers and a revision. Reopen two waiting iterations and prove a response advances only its target. Verify opaque repeated paths and snapshot metadata.
- [x] 2.2 Add SDK and HTTP resume operations over the same authorization check. Race duplicate replies and reject malformed, stale, expired and revoked requests without effects.
- [x] 2.3 Expose workflow events and a common final result. Compare direct execution, streamed completion and inspection for success, wait, cancellation, policy stop and failure.
- [x] 2.4 Test custom progress redaction, history gaps and disconnect during a nested wait. Publish a reconnect example and verify observation starts no work.

## 3. P1 — Routing and recovery (G4, G5, G6)

- [x] 3.1 Add opt-in all-match routing and selected joins. Test zero and two matches, predicate failure, reversed completion, restart and unchanged first-match behavior. Cover stable labels, prior-output mapping, nested lists and both post-test loop predicates.
- [x] 3.2 Persist timer and retry wakeups under G2. Use a fake clock to test worker release, restart, cancellation, deadlines and two competing wakeups.
- [x] 3.3 Add default and per-step retry rules. Verify delay, exhaustion, permanent failures and ambiguous delivery without duplicate writes. Include zero overrides and recorded error routing.
- [x] 3.4 Implement typed early exit and finish/error notifications. Test a failing observer and verify the committed outcome stays unchanged.
- [x] 3.5 Validate selected-step fork requests and overrides. Deny active, expired, foreign or incompatible sources before creating lineage. Race duplicate replay IDs and compare streamed results.
- [x] 3.6 Recompute affected descendants in an isolated fork. Assert an unchanged source, retained prerequisites, fresh review and zero live effects. Document and exercise routing, retry and replay examples.

## 4. P1 — Schedule controls (G7)

- [x] 4.1 Add authorized per-schedule status and paged history. Verify idempotent pause, compatible redeploy and independence from manual runs. Cover one-off rearm, end times, payload-only edits and removal.
- [x] 4.2 Exercise two workers across a repeated local hour under each missed-tick policy. Assert one admission per eligible UTC identity and no subject substitution.
- [x] 4.3 Expose SDK, HTTP and Studio controls. Document the behavior and test two schedules, denied access and restart with one paused.

## 5. P2 — Definitions and runners (G8, G9)

- [x] 5.1 Validate registered data-only graph dependencies. Reject cycles, code, schema mismatches and unknown references atomically in SDK tests.
- [x] 5.2 Add reviewed versioned publication and retrieval over HTTP. Reopen after replacement and verify old waits and new starts route to distinct pinned versions. Separate read, publish and run rights and test reverse dependency order.
- [x] 5.3 Define runner capabilities and pin selection. Test missing capabilities, unavailable versions and denial before dispatch.
- [x] 5.4 Run the same wait, claim loss, cancellation and redelivery tests on native and synthetic adapters. Publish an evidence table distinguishing tested adapters from unverified vendors. Distinguish dispatch from completion and test stale claims.

## 6. Integrated verification

- [x] 6.1 Reopen legacy and new checkpoint fixtures in both SQL backends. Verify identity, approval, state, receipts and fail-closed handling of unknown versions during rollback.
- [x] 6.2 Run cargo fmt --all -- --check, cargo clippy --workspace --all-targets --locked -- -D warnings, cargo test --workspace --locked and openspec validate --all --strict. Record failures, skips and isolated database results separately.
- [x] 6.3 Reconcile G1–G9 against executed tests and the current archive inventory in the parity report. Preserve unverified live GTM status unless independent rollout evidence exists.
