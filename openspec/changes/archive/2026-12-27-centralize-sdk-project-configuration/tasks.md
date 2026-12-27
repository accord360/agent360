# Tasks

## 1. SDK configuration and launch

- [x] 1.1 Extend typed project selection and generated modules for server, ordered middleware, auth, stores, profiles, integrations and separately registered custom behavior.
- [x] 1.2 Route zero-argument startup through SDK defaults, typed input resolution, validation and shared bootstrap. Implement middleware ordering and reusable demo, Slack, inspection, release and recovery hooks.
- [x] 1.3 Test starter and customized launches, default and override precedence, middleware order and rejection, auth boundaries, invalid references, store selection and independent integration activation.

## 2. GTM migration

- [x] 2.1 Move shared identities and project-specific components under agent360_src. Register them in project.rs including approval, Slack link policy, demo actions and retained releases.
- [x] 2.2 Bind live Gemini for GTM and HR across Cargo and Compose. Preserve model overrides and bounds, reject fixture selection and report missing or blank credentials safely. Isolate simulations in tests.
- [x] 2.3 Switch main to the starter launch!() line, migrate test and build references and remove src/deployment. Check for stale imports and duplicate wiring.

## 3. Verification and guidance

- [x] 3.1 Test Gemini configuration without network, credential failures and redaction, legacy selector rejection, deterministic test injection, credential-free inspection and unrelated provider choices.
- [x] 3.2 Exercise CLI, authenticated HTTP, demo approvals, Slack verification and delivery, route and source inventory, release hashes and restart recovery with pending approvals and receipts.
- [x] 3.3 Update starter guidance, GTM README, application, development and provider docs, environment examples and Compose instructions. Cover custom registrations, migration, live costs, credentials and offline tests.
- [x] 3.4 Run formatting, workspace checks and tests, verify Compose configuration and strictly validate this change. Record any unavailable external checks.

## Verification

- Formatting, locked all-target workspace checks, Clippy with warnings denied, source and environment checks, and strict OpenSpec validation passed.
- The workspace run passed 473 tests and ignored 31. Nine loopback HTTP tests failed across two provider targets. Both compiled targets passed in full on a single-threaded rerun (4 unit tests and 25 protocol tests).
- The six terminal scenarios, standalone scaffold test and offline public API check passed. These exercise the SDK starter, credential validation, demo, authenticated HTTP, CLI and replay.
- Compose configuration validated for demo, gtm-agents and full. No live Gemini or Slack calls were made. Container persistence, external PostgreSQL and pinned renderer checks were not run.

## Shared Flash-Lite profile
- [x] 4.1 Remove GTM and HR model wrappers, select flash-lite directly, preserve test-only responses, and update metadata, defaults, and tests.

## Named triggers
- [x] 5.1 Infer trigger types from typed settings and channels, remove redundant GTM registrations, and verify routes and the standalone consumer.

## Agent memory
- [x] 6.1 Bind named policies on agents, remove standalone GTM project selections and verify source evidence and behavior.
