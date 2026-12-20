# Tasks

## 1. Compose the SDK and GTM example

- [x] 1.1 Capture GTM and HR registration, graph, approval and checkpoint fixtures. Verify compatibility with simplify-agent360-api.
- [x] 1.2 Add direct typed tool and step handles, sequential composition and named reviewed agent calls. Test invalid types, stable identities and legacy constructors.
- [x] 1.3 Derive message routes and access policy from per-agent bindings. Test shared transports, ambiguous targets and denied HR Slack ingress.
- [x] 1.4 Migrate GTM component modules, reuse answer, keep central composition and verify lead grounding, notifications, webhook and offline smoke tests.

- [x] 1.5 Inline GTM Web and Slack and HR Web bindings in their agent files. Remove the example surface helpers and module wiring, update the guide, and keep central orchestration and shared transport ownership.
- [x] 1.6 Test simultaneous Web and Slack conversations for the same caller, verify reply and thread isolation, and retain HR Slack denial. Defer cross-surface sharing.

## 2. Persist components

- [x] 2.1 Define component descriptors, editable schemas, dependencies and secret filtering for every registry kind. Check discovery against actual registrations.
- [x] 2.2 Add PostgreSQL catalog, revision, edge, snapshot and audit migrations. Verify upgrades and environment isolation on disposable PostgreSQL.
- [x] 2.3 Implement transactional startup reconciliation before ingress. Test concurrent seed, restart, incompatible release, changed defaults, removal and failed readiness.
- [x] 2.4 Pin snapshots to executions including child work and retries. Test historical runs and cross-instance activation.

## 3. Application administration

- [x] 3.1 Add authenticated discovery, detail and history endpoints and read-only demo capabilities. Test role boundaries and redaction.
- [x] 3.2 Implement scoped drafts, server validation, isolated previews, publication, audit and restore. Test stale edits, forbidden fields and transactional rollback.
- [x] 3.3 Verify the active prompt reaches model requests and effective limits, tool selection, step parameters and channels govern new traffic.

## 4. React Studio

- [x] 4.1 Set up React, TypeScript, TanStack Start, Bun and Tailwind in apps/studio-web. Reuse accord360-web conventions, @accord360/ui ThemeRoot, theme CSS and shared shadcn/ui controls. Build connection, searchable catalog, readiness and relationship views.
- [x] 4.2 Add prompt and typed configuration forms, revision comparison, preview, publish, restore and conflict handling. Test with BA and developer roles.
- [x] 4.3 Exercise a BA prompt change end to end through PostgreSQL, server restart and browser disconnect.

- [x] 4.4 Configure same-origin deployment, scoped sessions and authorized deep links. Verify production builds exclude the local sync service.
- [x] 4.5 Review browser screenshots in light and dark themes at wide and narrow sizes. Test keyboard access, draft preservation and error states and run the same BA fixture across local and hosted Studio.

- [x] 4.6 Publish new agent bindings from eligible destinations on agent detail. Verify authorization, duplicates, unavailable states, persistence, live routing and conversation isolation with an eligible fixture.
- [x] 4.7 Keep shared channels separate from agent connections across Studio. Verify agent-scoped enable and disable, access checks, routing, counts and navigation.
- [x] 4.8 Consolidate Instructions and Surfaces under Agents, retire standalone prompt and channel views, verify navigation and revision controls.
- [x] 4.9 Render authorized workflow topology and nested targets, with a top-level searchable Steps library and usage links.
- [x] 4.10 Add and execute offline GTM examples composing tool, agent and workflow steps with branching.
- [x] 4.11 Add safe Markdown instructions preview and coherent agent history, with scoped atomic restore, concurrency, permission and persistence checks.
- [x] 4.12 Route ordinary GTM chat to the configured provider after incomplete leads, clarify offline mode and verify tool grounding and conversation isolation.
- [x] 4.13 Configure per-agent approved models, test persisted selection, restore, authorization, generation pinning and isolated runtime requests.
- [x] 4.14 Add optional local input and output JSON Schemas to Settings and verify validation, runtime boundaries, version history and default text behavior.
- [x] 4.15 Support Internal and surface-enabled exposure on one agent type, preserving bindings independently from typed workflow use.
- [x] 4.16 Add local-only webhook and cron trigger drafts in Studio. Exclude internal user-message triggers and verify no publication or activation.
- [x] 4.17 Add vertical workflow layout and contextual inspector with workflow-local trigger drafts.
- [x] 4.18 Test eligible deterministic steps in isolation from the inspector and library, including permissions and input validation.
- [x] 4.19 Make Steps a top-level library. Group explicitly identified definitions once per version, preserve registration-specific links, permissions and testing, and redirect old URLs.
- [x] 4.20 Edit and restore input and output JSON Schemas per step definition and version in Steps and workflow inspectors. Enforce published constraints during execution and isolated tests with shared impact and access checks.
- [x] 4.21 Extend reviewed developer-only local sync to editable GTM configuration. Show active revision differences, reject source conflicts and distinguish read-only code and browser drafts. Verify rebuild and isolated round trips.
- [x] 4.22 Support project-provided local source bindings, reviewed component file edits including Rust, identity and conflict checks, explicit rebuild status and portable development setup.
- [x] 4.23 Add authorized Test panels for agents, workflows, steps, models and tools. Return actual output with comparison and explicit unavailable reasons for unsafe operations.
- [x] 4.24 Remove the Models collection and sidebar, route legacy links to Agents and retain model settings and tests in agent detail.
- [x] 4.25 Show registered trigger-to-workflow bindings in Triggered Workflows, including internal user messages, preserving distinct routes and linking to existing workflow definitions.
- [x] 4.26 Add checkpointed For Each list and integer range iteration with sequential and bounded parallel execution, ordered collection, per-item errors, step and workflow bodies, SDK and Studio topology.
- [x] 4.27 Add registered Triggers separately from route bindings. Save scoped local webhook and cron drafts, reject conflicts, and keep internal triggers read-only without changing dispatch.
- [x] 4.28 Validate webhook authentication references and local schedule plans including wall-clock recurrence, timezone, anchored intervals and delays.
- [x] 4.29 Expand the GTM showcase with runnable local cron, range planning, input quality checks, approvals, errors and trace examples alongside existing chat, tool, fan-out and nested flows.
- [x] 4.30 Separate definition graphs from route detail. Workflows show only executable topology. Each Triggered Workflows entry opens the same definition with exactly its selected trigger.
- [x] 4.31 Offer Create new on Agents, Workflows, Triggers, Triggered Workflows, Steps and Tools. Allow editors to save and reopen scoped inactive local drafts, validate names and references, keep registered counts and runtime unchanged.
- [x] 4.32 Use shared Accord360 shadcn controls first. Provide search, filters, sort and Settings first on all six collections, current values before editing, scoped review and save actions, separate Graph tab and explicit read-only limits.
- [x] 4.33 Provide visual input and output schema editing with types on each field and array item, nested objects, required flags and type-specific limits. Preserve advanced JSON and distinguish published agent/step constraints from local workflow/tool proposals.
- [x] 4.34 Label read-only user message triggers “Built-in” across Studio, preserving punctuation, identifiers and behavior. Verify the list and detail in the local preview.

## 5. Local sync to code

- [x] 5.1 Add developer-owned source bindings, including a GTM prompt file and typed configuration defaults. Verify existing behavior after extraction.
- [x] 5.2 Implement a dev-only TanStack Start server function with exact origin, CSRF and single-use diff confirmation. Gate sync by local opt-in, permission and workspace identity. Test remote denial, path traversal, symlinks, secrets and unsupported expressions.
- [x] 5.3 Implement revision and field selection, three-way comparison, explicit diff confirmation, safe writes and rollback. Test dirty files, concurrent edits and cancellation.
- [x] 5.4 Rebuild with synced defaults, verify no implicit publish or Git actions, and check identical startup does not duplicate a revision.

## 6. Portable workspaces and tracing

- [x] 6.1 Introduce scoped connection discovery, typed runtime and control-plane clients, capability negotiation and a persistent environment switcher. Test offline local use and limited self-hosted servers.
- [x] 6.2 Scope storage, authorization, audit, streams and query state end to end. Test tenant isolation, stale responses, direct API denials and remote sync prevention.
- [x] 6.3 Add bounded local telemetry, exporter coexistence, redaction and scoped run search and trace endpoints. Test retention, resume, missing spans and collector failure.
- [x] 6.4 Build playground to run navigation, SSE history, child links and trace waterfall. Test a fixture tool call and a failed step linked to the correct revision.
- [x] 6.5 Build managed application, agent and workflow creation using shared editors. Add preview, publish, deploy, status and rollback against an isolated managed contract server.
- [x] 6.6 Exercise an empty managed project through creation, deployment and trace inspection with fixtures. Test duplicate requests, quota denial and failed deployment. Document the production backend dependency.

## 7. OpenTelemetry across triggers

- [x] 7.1 Configure Rust OpenTelemetry traces, structured logs and metrics in host bootstrap with optional OTLP, local collection, redaction, queue limits and shutdown flush.
- [x] 7.2 Allocate one trace per accepted root at shared dispatch, persist correlation with deduplication and link trusted upstream contexts. Propagate across worker boundaries, retries, pauses and children.
- [x] 7.3 Add correlated lifecycle logs, bounded counters, histograms and optional exemplars. Add scoped Studio log and metrics queries alongside the trace waterfall.
- [x] 7.4 Verify distinct traces for same-thread Web and Slack messages, webhooks, simultaneous cron firings and all registered trigger paths. Test duplicate races, fan-out, restart, cancellation, timeout and explicit rerun.
- [x] 7.5 Capture all three OTLP signals with a local test receiver. Assert correlation, redaction, metric cardinality, correct terminal accounting, tenant isolation and graceful collector failure.

- [x] 7.6 Inventory emitted names and values, expose grouped SDK telemetry constants from canonical definitions and retain existing wire names. Document units, signal applicability and cardinality.
- [x] 7.7 Generate the Studio vocabulary from the same catalog. Compile an SDK-only example and compare captured signals against the exported catalog. Reject correlation IDs in the metric label set.

## 8. Acceptance

- [x] 8.1 Document OpenTelemetry configuration and trace boundaries, SDK migration, example layout, local Studio connection, database migration, permissions, publish, restore and sync workflows.
- [x] 8.2 Run formatting, locked workspace checks and tests, strict Clippy, offline demos, PostgreSQL and browser acceptance checks, Bun frozen install, typecheck, UI tests and production build and strict OpenSpec validation.

## Verification notes

- Ran locked workspace checks, strict Clippy, formatting, 196 ordinary tests, offline examples and four opt-in PostgreSQL tests. The catalog tests cover concurrent reconciliation, changed defaults, retirement and publication from a second application instance. A paused execution resumed with its original prompt.
- Used the local Studio role for browser review, publication, reload and restore. Verified persistence separately after restart. Checked light and dark assets, the connection form and a playground trace on port 43612. Frozen install, typecheck, four Bun tests and production build passed.
- Cancelled and confirmed a development sync against a disposable GTM prompt. Rebuilt twice and checked that the active prompt stayed published and the candidate revision count remained stable. Checked the production server bundle for the development-only module.
- Captured OTLP logs, traces and metrics locally. Compared generated Studio constants with the SDK example. Comprehensive trigger coverage, managed workspaces, isolated draft execution and the remaining acceptance scenarios above are still open.
- Surface attachment verification covered a disposable GTM fixture with Web initially eligible, draft denial, browser publication, actual Web dispatch, PostgreSQL restart, duplicate and unauthorized API rejection. The SDK test checks cross-instance activation and isolation of matching Web and Slack thread names. No real Slack traffic was sent.
- Verified GTM and HR Instructions and Surfaces in Chrome, including revision restore on an isolated fixture. Checked Accord360 light, dark and system reset, legacy redirects, step search and usage links, graph navigation and mobile fit. Executed both lead-intake outcomes and the parallel demo-follow-up offline.
- Verified Markdown safety, name and prompt publication, surface changes, restore across generations, HR isolation and restart persistence on an isolated PostgreSQL fixture. Verified the configured Gemini model in a loopback Studio session with synthetic chat, incomplete lead intake and a subsequent topic change. No Slack sends.
- Verified model selection with a recording provider, typed zero-surface agent, binding preservation, schema rejection, agent isolation, restore and reopen on PostgreSQL. Tested workflow inspector, local-only trigger drafts and isolated deterministic steps in Chrome. Confirmed 401 without credentials and 403 for tool, workflow and agent tests.
- Verified that Steps is a top-level sibling with matching counts across the dashboard, sidebar and library. Verified 16 entries from 18 registrations, legacy links with search, usage navigation, isolated Test step and mobile workflow inspection.
- For Each verification covers bounded range iteration, order, duplicate inputs, null results, item errors, approvals, plan drift, retry and real child workflows. The untriggered batch-follow-up example brings the demo to seven workflows and nineteen step definitions.
- Verified three registered triggers and four route bindings, local webhook drafts, conflicts, authentication references, time zones, interval starts and fixed delays. No new listeners or schedules were started.
- Verified ten workflows, six triggers and seven bindings. Chrome checked separate definition and binding graphs, reload, local creation and Settings-first navigation on all six collections. Executed capacity planning and lead audit through Studio. Local webhook runs covered success, failure and approval, with trace inspection. The scheduler test used a synthetic clock.
- Verified typed visual input and output builders on agents, steps, tools and workflows in Chrome, including required fields, nested items, range rejection and JSON round trips. Typed output metadata used an isolated offline API. Tool and workflow edits remain local proposals.
- Verification passed 214 workspace tests, nine additional PostgreSQL tests (migration on a fresh database), 17 Studio tests, type checking, production build and Clippy with warnings denied.
