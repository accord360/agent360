# Tasks

## 1. Resolve a workspace and its stores

- [x] 1.1 Define workspace discovery and shared CLI and Studio project selection. Test project listing, explicit selection, unauthorized and ambiguous roots, switched projects, stale mappings and standalone compatibility.
- [x] 1.2 Add registered storage specifications, adapter requirements and per-role bindings to the SDK manifest. Migrate GTM declarations without moving existing data. Verify shared and separate role configurations and redaction.
- [x] 1.3 Implement the registered storage factory in GTM's `storage/primary.rs` using the SDK adapter contracts. Verify in-memory fixture, SQLite, PostgreSQL and supplied-store selection. Prove the harness uses the returned handles, shared roles build once and discovery performs no activation. Document selectors and secret boundaries.
- [x] 1.4 Bind GTM and HR memory builders to their declared roles. Test shared and distinct stores, restart, user and thread boundaries, optional dependency rejection and exclusion of deleted or expired facts from recall. Verify disabled features open no optional adapters.
- [x] 1.5 Test factory lifecycle and failure cleanup with instrumented adapters. Exercise conflicting selectors, failed opens, missing capabilities, volatile live Slack and downstream failure. Verify no fallback, partial admission, leaked credentials, duplicate close or closure of borrowed stores.
- [x] 1.6 Exercise populated disposable SQLite and PostgreSQL bindings through the GTM launcher. Reopen run history, approvals, conversations and Slack receipts without delivery. Verify unchanged data and document migration and rollback checks.

## 2. Select and isolate the project

- [x] 2.1 Add the authorized Studio project picker, CLI project selection and storage review UI. Verify a Coding Agents policy edit produces a project-only diff and cannot reuse a GTM confirmation.
- [x] 2.2 Resolve and validate environment storage bindings on activation. Test project isolation on shared databases and artifact stores, missing capabilities, migration safety, retention and rollback with pending runs.
- [x] 2.3 Exercise a disposable GTM Agents and Coding Agents monorepo through CLI and Studio. Use synthetic patch artifacts, test results and Slack receipts. Reuse IDs across projects, switch environments, restart and demonstrate that each project retains only its own state, releases and reviewed files.

## 3. Bind and test GTM application data and reporting

- [x] 3.1 Resolve the typed entry point, logical stores and consumers for both monorepo projects. Test same-named stores, current data reuse, unsafe fallbacks and mismatched declarations.
- [x] 3.2 Implement typed, scoped table access and migrations. Test same-scope references, grant separation, concurrent duplicate operations, failure between writes, changed inputs and two projects sharing a backend. Verify Studio schema review never applies DDL or exports rows.
- [x] 3.3 Bind the runtime workspace and sandbox to the reporting workflow. Verify mount limits, denied network, expiry, revocation, cleanup and no host execution. Exercise disposable adapters with a synthetic report and document which checks require a sandbox host.
- [x] 3.4 Interrupt after persistence and after rendering. Restart under the same operation ID and verify one assessment, one accepted report, no cross-project reads and no real messages.
