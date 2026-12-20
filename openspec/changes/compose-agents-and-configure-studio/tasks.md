# Tasks

## 1. Compose the SDK and GTM example

- [ ] 1.1 Capture GTM and HR registration, graph, approval and checkpoint fixtures. Verify compatibility with simplify-agent360-api.
- [ ] 1.2 Add direct typed tool and step handles, sequential composition and named reviewed agent calls. Test invalid types, stable identities and legacy constructors.
- [ ] 1.3 Derive message routes and access policy from per-agent bindings. Test shared transports, ambiguous targets and denied HR Slack ingress.
- [ ] 1.4 Migrate GTM component modules, reuse answer, keep central composition and verify lead grounding, notifications, webhook and offline smoke tests.

## 2. Persist components

- [ ] 2.1 Define component descriptors, editable schemas, dependencies and secret filtering for every registry kind. Check discovery against actual registrations.
- [ ] 2.2 Add PostgreSQL catalog, revision, edge, snapshot and audit migrations. Verify upgrades and environment isolation on disposable PostgreSQL.
- [ ] 2.3 Implement transactional startup reconciliation before ingress. Test concurrent seed, restart, incompatible release, changed defaults, removal and failed readiness.
- [ ] 2.4 Pin snapshots to executions including child work and retries. Test historical runs and cross-instance activation.

## 3. Application administration

- [ ] 3.1 Add authenticated discovery, detail and history endpoints and read-only demo capabilities. Test role boundaries and redaction.
- [ ] 3.2 Implement scoped drafts, server validation, isolated previews, publication, audit and restore. Test stale edits, forbidden fields and transactional rollback.
- [ ] 3.3 Verify the active prompt reaches model requests and effective limits, tool selection, step parameters and channels govern new traffic.

## 4. React Studio

- [ ] 4.1 Set up React, TypeScript, TanStack Start, Bun and Tailwind in apps/studio. Reuse accord360-web conventions, @accord360/ui ThemeRoot, theme CSS and shared shadcn/ui controls. Build connection, searchable catalog, readiness and relationship views.
- [ ] 4.2 Add prompt and typed configuration forms, revision comparison, preview, publish, restore and conflict handling. Test with BA and developer roles.
- [ ] 4.3 Exercise a BA prompt change end to end through PostgreSQL, server restart and browser disconnect.

- [ ] 4.4 Configure same-origin deployment, scoped sessions and authorized deep links. Verify production builds exclude the local sync service.
- [ ] 4.5 Review browser screenshots in light and dark themes at wide and narrow sizes. Test keyboard access, draft preservation and error states and run the same BA fixture across local and hosted Studio.

## 5. Local sync to code

- [ ] 5.1 Add developer-owned source bindings, including a GTM prompt file and typed configuration defaults. Verify existing behavior after extraction.
- [ ] 5.2 Implement a dev-only TanStack Start server function with exact origin, CSRF and single-use diff confirmation. Gate sync by local opt-in, permission and workspace identity. Test remote denial, path traversal, symlinks, secrets and unsupported expressions.
- [ ] 5.3 Implement revision and field selection, three-way comparison, explicit diff confirmation, safe writes and rollback. Test dirty files, concurrent edits and cancellation.
- [ ] 5.4 Rebuild with synced defaults, verify no implicit publish or Git actions, and check identical startup does not duplicate a revision.

## 6. Portable workspaces and tracing

- [ ] 6.1 Introduce scoped connection discovery, typed runtime and control-plane clients, capability negotiation and a persistent environment switcher. Test offline local use and limited self-hosted servers.
- [ ] 6.2 Scope storage, authorization, audit, streams and query state end to end. Test tenant isolation, stale responses, direct API denials and remote sync prevention.
- [ ] 6.3 Add bounded local telemetry, exporter coexistence, redaction and scoped run search and trace endpoints. Test retention, resume, missing spans and collector failure.
- [ ] 6.4 Build playground to run navigation, SSE history, child links and trace waterfall. Test a fixture tool call and a failed step linked to the correct revision.
- [ ] 6.5 Build managed application, agent and workflow creation using shared editors. Add preview, publish, deploy, status and rollback against an isolated managed contract server.
- [ ] 6.6 Exercise an empty managed project through creation, deployment and trace inspection with fixtures. Test duplicate requests, quota denial and failed deployment. Document the production backend dependency.

## 7. OpenTelemetry across triggers

- [ ] 7.1 Configure Rust OpenTelemetry traces, structured logs and metrics in host bootstrap with optional OTLP, local collection, redaction, queue limits and shutdown flush.
- [ ] 7.2 Allocate one trace per accepted root at shared dispatch, persist correlation with deduplication and link trusted upstream contexts. Propagate across worker boundaries, retries, pauses and children.
- [ ] 7.3 Add correlated lifecycle logs, bounded counters, histograms and optional exemplars. Add scoped Studio log and metrics queries alongside the trace waterfall.
- [ ] 7.4 Verify distinct traces for same-thread Web and Slack messages, webhooks, simultaneous cron firings and all registered trigger paths. Test duplicate races, fan-out, restart, cancellation, timeout and explicit rerun.
- [ ] 7.5 Capture all three OTLP signals with a local test receiver. Assert correlation, redaction, metric cardinality, correct terminal accounting, tenant isolation and graceful collector failure.

- [ ] 7.6 Inventory emitted names and values, expose grouped SDK telemetry constants from canonical definitions and retain existing wire names. Document units, signal applicability and cardinality.
- [ ] 7.7 Generate the Studio vocabulary from the same catalog. Compile an SDK-only example and compare captured signals against the exported catalog. Reject correlation IDs in the metric label set.

## 8. Acceptance

- [ ] 8.1 Document OpenTelemetry configuration and trace boundaries, SDK migration, example layout, local Studio connection, database migration, permissions, publish, restore and sync workflows.
- [ ] 8.2 Run formatting, locked workspace checks and tests, strict Clippy, offline demos, PostgreSQL and browser acceptance checks, Bun frozen install, typecheck, UI tests and production build and strict OpenSpec validation.
