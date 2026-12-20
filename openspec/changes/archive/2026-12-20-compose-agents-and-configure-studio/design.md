# Design

## Context

The GTM example repeats surface policy and route declarations and binds answer via context.call(0, input). WorkflowBuilder still requires complete Node records. Studio currently has StudioConnection and RunSummary only.

Borrow typed sequencing from [Rig pipelines](https://docs.rs/rig-extra/latest/rig_extra/pipeline/index.html), direct attachment from [Rig agents](https://docs.rs/rig/latest/rig/struct.Agent.html) and [function tools](https://docs.rs/rig-core/latest/rig_core/attr.tool_macro.html). Keep Agent360's durable graph, stable step IDs and review semantics. [Mastra Editor](https://mastra.ai/docs/studio/editor) informs draft and publication behavior. Here the developer always supplies the initial configuration.

## Goals / Non-Goals

A developer defines each component once. A BA can find, edit, test and publish configuration without rebuilding. Studio connects to an existing server. Arbitrary code execution, database access from the browser and a visual workflow programming language are out of scope.

## Decisions

### Compose directly

Proposed Rust, with generated typed handles for annotated functions and explicit stable IDs.

```rust
let sales = AgentBuilder::new("gtm")
    .display_name("GTM Bot")
    .model(model)
    .instructions(GTM_INSTRUCTIONS)
    .tool(qualify_lead::tool())
    .build()?;
let sales = MessageAgent::new(sales.registration())
    .surface((WEB.into(), ChatSurface::Web))
    .surface((SLACK.into(), ChatSurface::Slack));

let flow = WorkflowBuilder::new("gtm-flow")
    .version("2")
    .then(validate_lead::step())
    .then(answer(&sales).review_if(require_approval, DEMO_OWNER))
    .max_steps(8)
    .build()?;

let app = ApplicationBuilder::new("gtm-agents")
    .on_message(sales, flow)
    .build()?;
```

The example shows message composition only. Keep the existing grounded handler, store, launch settings, webhook and notifications in the full app. The shared answer helper creates a named agent call step using a typed reference. Each then consumes the previous output, with root input for the first and End for the last. Preserve declared effects, require explicit effect classification for custom steps, and reject incompatible schemas. Keep explicit graph nodes for complex joins, loops and branching. Support existing macros and registrations alongside direct typed handles. No discovery by folder scanning.

### Make ownership obvious

```text
src/
  main.rs                 launch
  application.rs          compose agents, flows, triggers and services
  agents/{gtm,hr}.rs      prompts, models, tools, limits and surface selection
  agents/lead_intake.rs   grounded intake
  workflows/{gtm,hr}.rs   validation, topology and review
  workflows/steps/        reusable answer and other named steps
  tools/                  typed implementations
  connections/slack.rs    shared transport and secret references
  notifications/          outbound routing
```

Declare Web and Slack inline in src/agents/gtm.rs and only Web in src/agents/hr.rs. Retire src/surfaces/web.rs, src/surfaces/slack.rs and the module wiring. Keep transports and credentials in shared connections and application orchestration in src/application.rs. Route replies only to the originating conversation, surface and thread. Cross-surface sharing is deferred. A binding belongs to one agent and references one installed connection where needed. A connection grants no access by itself. Reject ambiguous inbound destinations. A webhook or cron can launch a workflow without a chat surface. Derive routing, authorization and discovery from the same validated bindings. Keep SDK-local routes internal.

### PostgreSQL is the durable catalog

Use additive migrations alongside existing state tables. Scope every key and foreign key by application and environment, with release compatibility tracked separately.

| Table | Content |
| --- | --- |
| agent360_components | Stable kind and ID, lifecycle, active revision, last seen release |
| agent360_component_versions | Immutable revision, parent, code fingerprint, schema, editable fields, JSONB configuration, origin, actor and time |
| agent360_component_edges | Source revision, relation, target kind and ID, ordering |
| agent360_config_snapshots | Immutable manifest of revision IDs, release and validated generation |
| agent360_config_audit | Draft, validation, publish and restore actions with actor and revision references |

Persist agents, prompts, providers, model configurations, tools, workflows, steps, surfaces, bindings, connections, triggers, schedules, routes, memory policies, notifications, sinks and custom components. Include application settings and component schemas. Store implementation IDs and safe secret aliases only. Never serialize closures, credentials, connection strings, user conversations or runtime clients. Developer-owned handlers resolve from the compiled registry. Give each prompt its own ID so changing copy cannot silently change permissions.

After registry validation and before enabling ingress, reconcile under an application-scoped transaction lock. Insert version one from developer declarations for new components. Identical startup is a no-op. Record changed code defaults as reviewable candidates and preserve existing publications. If both sides changed, Studio shows the prior baseline, new code and live configuration. Revalidate against the current release. Block incompatible activation, report the exact field and keep healthy instances on the last compatible release. Retire removed IDs without deleting history or enabling absent code. A returning ID requires explicit reconciliation. Concurrent starts must converge. PostgreSQL failure in configured durable mode fails readiness. Existing in-memory and SQLite demos can advertise read-only discovery without pretending to persist Studio edits.

### Server contract and Studio

API mode exposes the following versioned routes through the existing listener. CLI-only runs open no ports. Studio uses a configured URL and scoped authentication. Ordinary chat tokens confer no administration permissions.

| Route under /v1/admin | Purpose |
| --- | --- |
| GET /application | Application, environment, release, active generation and capabilities |
| GET /components and /components/{kind}/{id} | Paginated catalog and detail with edges, field schemas, values, origins, readiness and edit rights |
| GET /components/{kind}/{id}/versions | Revision history and diff inputs |
| POST /drafts | Save changes against an expected generation, including restore from history |
| POST /drafts/{id}/validate and /preview | Check graph, schemas and permissions, then simulate using isolated fixture data |
| POST /drafts/{id}/publish | Authorize, compare generation and atomically activate the validated snapshot |

Use distinct read, edit, preview and publish grants scoped to application, environment and component. A BA may hold all four. Enforce developer-declared constraints server-side on every write. Permit prompt text, model choices and limits, tool enablement, step parameters, schedules, retention and channel toggles within allowed bounds. Use declared choices for registered targets. Deny edits to credentials, executable bodies, identity, authorization and mandatory approvals. Unknown fields fail closed. Redact diagnostics. Return 409 on stale generation, 422 on invalid settings and 403 on denied edits.

Pin a generation at run creation, including child runs, retries and resumed checkpoints. Resolve effective instructions in the actual model request and enforce effective bindings at ingress. Refresh other replicas before accepting new work against a newly published generation. Always recheck current authorization. Preserve replay of existing events. Persist audit records transactionally. Restore creates a new revision.

In apps/studio-web implement a web workspace with connection and environment indicator, searchable catalog, relationships, prompt editor, schema-driven forms and revision history. Show developer default, active value, pending diff and disabled reasons. A BA opens GTM, edits the prompt, previews the 12-seat Acme fixture, reviews the diff and publishes. Verify the next fresh chat uses the revision. Closing the browser tab leaves the server running.

### React Studio using Accord360 UI

Build apps/studio-web as a React and TypeScript application using TanStack Start, Bun for package management and scripts, and Tailwind CSS. Follow accord360/apps/accord360-web for the root route, theme and Vite setup. Use its compatible @accord360/ui package (currently 0.7.0), ThemeRoot and @accord360/ui/theme.css. Reuse shared navigation, forms, dialogs, tabs and table controls. The shared package owns shadcn/ui primitives. Add missing general components upstream. Keep domain-specific prompt diffs, workflow relationships and channel readiness views in Studio. Avoid a second theme, global resets or vendored component registry.

Use a separate web build and Bun lockfile. Preserve the existing Rust view-data library for compatibility while keeping the API contract independent. No native client build. A developer can run the UI and Rust server independently. Proxy /studio/ and the authenticated admin API under one origin in deployed environments. Bind the backend to trusted configuration, never an arbitrary URL supplied in a query string. Keep credentials out of client bundles, serialized loader data and URLs. Use scoped sessions, origin checks, CSRF protection and authorized deep links. Keep execution and all PostgreSQL operations in the Rust server.

Use a resizable navigation rail, central editor and collapsible inspector. Keep environment and unsaved status visible beside the publication action. Offer inline and side-by-side revision diffs, keyboard commands, visible focus, high contrast light and dark themes, readable typography and status labels independent of color. Collapse secondary panes into drawers on narrow screens. Capture browser screenshots at representative sizes for catalog, editor, channel readiness, conflict and publication states. Test loading, empty, denied, offline and failed-save states with draft preservation.

### One Studio across deployments

Keep one React route tree, query layer, component editors and run inspector. The connection switcher shows the selected server, organization, project, application and environment throughout editing and publication. Local mode uses a single development workspace without cloud sign-in. Self-hosted mode connects to a trusted deployment. Managed mode authenticates to a control plane that lists authorized workspaces and proxies the same application contracts. A managed control plane can create applications before a runtime exists. Discovery starts at the connection level, so an empty managed project can show Create application.

| Capability | Local | Self-hosted | Managed |
| --- | --- | --- | --- |
| Catalog, playground, runs and traces | Local runtime | Customer server | Selected project and deployment |
| Edit, preview, publish and restore | With durable configuration | As authorized | As authorized |
| Sync to code | Explicit development opt-in | Disabled | Disabled |
| Create and deploy resources | Code or enabled authoring API | If advertised | Managed authoring API |

Negotiate API version and per-resource capabilities via GET /v1/admin/capabilities. Separate support from caller grants. Do not infer either from hostname. Never allow source sync for remote workspace selections even from a locally running Studio. Require trusted endpoints and server-enforced authorization on every request. Scope PostgreSQL identities, foreign keys, audit, snapshots and traces by tenant and project in addition to application and environment. Resolve scope from authenticated membership and validate requested identifiers. Partition query caches, draft buffers, streams and links by full scope and principal. On switch prompt about unsaved changes, cancel outstanding requests, disconnect streams and ignore stale responses. Show the destination and revision again before production publication. No automatic transfer of local prompts, data or telemetry to cloud.

### Develop and trace

Provide a playground with explicit fixture or authorized live execution. Open the resulting run directly in Runs. Support filtered cursor pagination by agent, workflow, status and time, with lookup by run or trace ID. Show pinned release and configuration, workflow events, approval pauses, child runs and a trace waterfall with nested step, provider and tool spans. Link a failed span back to the exact component revision. Reconnect to existing authorized SSE events by cursor. Distinguish recorded events from measured spans and mark missing, sampled or expired trace data explicitly.

Extend existing TelemetrySink collection without replacing configured exporters. Capture actual start time, duration, parentage, operation, status and safe revision references with trusted run correlation. Provide a bounded, opt-in local buffer with configurable retention, and a query adapter for durable or managed telemetry. Expose scoped GET /v1/admin/runs and /v1/admin/runs/{id}/trace. Restrict results by both trace grant and run visibility. Apply field allowlists before capture. Keep raw prompts, responses, credentials and tool arguments out of spans. Collection failures must not fail execution.

### OpenTelemetry for every trigger

Instrument the shared dispatch and root execution boundary using the [OpenTelemetry Rust SDK and OTLP exporters](https://opentelemetry.io/docs/languages/rust/exporters/). Keep names and safe attributes in core, lifecycle decisions in application/runtime and SDK initialization in executable hosts. Reuse existing propagation storage and bridge telemetry signals, structured tracing logs and metrics through a single configured pipeline. Avoid duplicate span creation or installing a second global subscriber. Keep existing metrics consumers and local Studio collection working with external export disabled.

**One distinct accepted user message or independently triggered root run gets one fresh trace ID.** The conversation is a grouping key. Each subsequent turn in the same Slack thread or Web conversation starts a new trace. Each webhook delivery that starts work and each distinct scheduled firing gets its own trace. Even a shared HTTP parent or scheduler tick cannot merge runs. Link verified upstream context using a span link. Ignore untrusted trace headers and payload identifiers. Independent new triggers from a workflow start linked traces. Delegation, fan-out children, tools and provider calls within the same root use child spans.

Generate and persist the root trace context alongside the deduplicated run receipt before processing. Concurrent duplicate deliveries resolve to the winning stored context. Retransmission, internal retries, approval decisions, crash recovery and resume are continuations. Close active spans on pause and start new spans under saved context on resume. A deliberate rerun with a new root ID starts a fresh linked trace. Preserve context across tasks, blocking threads and workers. Suppress extra root spans on idempotent replay. Record rejected ingress as safe adapter diagnostics without inventing a run.

- Traces include trigger dispatch, workflow, step, agent, provider, tool, persistence and delivery operations when performed. Record outcome, timings, safe trigger kind and pinned release. Use full recording by default when enabled. Report sampling, retention and export loss honestly.
- Structured lifecycle logs carry the run ID and native trace and span IDs. Use allowlisted event names and error classes. Exclude prompt text, webhook bodies, raw identity, tool arguments, secrets and unfiltered exception strings from all three signals.
- Metrics count accepted root starts and terminal outcomes once per logical execution under normal operation, with separate retries, deduplications, failures and duration histograms. Distinguish active work from paused time. Only bounded dimensions such as trigger kind, operation and outcome are allowed. Use exemplars where supported to navigate to traces. Never label metrics with run, trace, message, thread or caller IDs. Per-run timings and counters are available from spans and run records.
- Hosts configure resource identity, OTLP destination, authentication, batching, bounded queues and graceful flush. Collector failure cannot block execution. Expose dropped-signal diagnostics. No implicit cloud transmission.
- Studio shows a trace waterfall and correlated logs for the selected run plus aggregate trigger metrics with scoped access. Query through server adapters backed by the local buffer or configured observability store. OTLP export alone does not provide a query API.

### SDK telemetry vocabulary

Expose public string constants under agent360_sdk::telemetry, separate from the prelude. Reexport canonical core definitions through curated submodules. Keep existing core names and wire values stable. Exclude internal storage scopes and implementation details. Use upstream OpenTelemetry semantic conventions where applicable. The runtime and SDK must use the same definitions. Publish a machine-readable catalog for Studio and documentation from this source so TypeScript never maintains an independent copy.

| Module | Public names and coverage |
| --- | --- |
| operation | RUN, DISPATCH, WORKFLOW, STEP, AGENT, MODEL, TOOL and every other supported span operation |
| event | Structured lifecycle, approval, retry, cancellation, recovery and delivery log names |
| attribute | RUN_ID, TRIGGER_KIND, AGENT_ID, WORKFLOW_ID, STEP_ID, TOOL_NAME, provider, model, revision, timing, usage, error class and correlation keys |
| resource | Service name, version and deployment environment keys |
| metric | Every exported instrument name including COUNT and DURATION, with documented type and unit |
| label | Only approved bounded metric dimensions |
| outcome, trigger, surface | Defined status and trigger values, supported channel kinds and outcomes |
| propagation | W3C trace header names for trusted integrations |

Example downstream usage with no direct dependency on core or exporter crates.

```rust
use agent360_sdk::telemetry::{attribute, label, metric, operation, outcome};

let span_name = operation::TOOL;
let log_context = [(attribute::RUN_ID, run_id.as_str())];
let dimensions = [(label::OPERATION, span_name), (label::OUTCOME, outcome::SUCCESS)];
let duration_instrument = metric::DURATION;
```

Document each constant's wire spelling, signal applicability, units, sensitivity and cardinality. Correlation keys are for lookup. The SDK assigns trace and span identity from context. Constants never grant permission to override it. Custom instrumentation should use an application namespace for new operations. Deprecate renamed public constants with aliases and document any wire migrations.

### Managed creation contract

Introduce a typed control-plane adapter with list projects, create application, create agent, create workflow, validate, deploy and deployment status operations. A user in an empty project can name an agent, supply the first prompt, choose registered model, tools and bindings, then compose a workflow from typed catalog steps and agent calls. Store these as versioned declarative resources using the same schemas, constraints, previews and audit history as code-seeded applications. A code-seeded prompt still starts at developer version one. Managed-only resources survive runtime reconciliation and cannot inject executable code. Validate topology, permissions, quotas and bindings server-side. Use idempotency keys for creation and deployment. Publishing a revision and deploying it are separate actions. Show pending, failed and active releases and permit authorized rollback.

Implement local end-to-end flows and the shared UI now in the implementation phase. Exercise managed creation and deployment with a contract-test server until the managed platform exists. Keep unavailable operations hidden in real deployments. Provisioning infrastructure, billing and a production tenant service are separate future work.

### Local Studio sync to code

Keep defaults in developer-owned files when round-trip editing is desired. For GTM use agents/prompts/gtm.md loaded with include_str! and a typed, checked-in configuration file for supported structured values. Rust binds these sources to component IDs and field names. Inline expressions and computed values remain code-owned and display a reason when sync is unavailable. Provide a copyable patch suggestion for unbound text. Do not regenerate Rust functions.

A developer launches the local server with explicit source-sync opt-in and selects the matching workspace in Studio. Require loopback, matching app, environment and checkout identity, and a distinct developer permission. Studio reads the chosen immutable revision through the API. Only a development-only TanStack Start server function running on loopback may write to its explicitly configured checkout using a local binding manifest. Restrict requests to the exact local origin, authenticated developer session, CSRF token and short-lived, single-use confirmation tied to the reviewed diff. Resolve the immutable revision server-side. Accept binding IDs only. Exclude this function from deployed builds and the Rust admin API. Never accept arbitrary paths from server responses. Reject absolute paths, traversal, symlink escapes, secrets, unbound fields and stale file fingerprints. No remote file-write endpoint.

Select a draft or published revision, fields and destination, then preview a unified diff against disk. Compare the original developer baseline, current file and selected revision. Preserve unrelated changes, surface overlapping edits for manual resolution and recheck file hashes at confirmation. Stage replacements safely with rollback on failure. Validate typed files and run the example's local checks. Never auto-commit, push, publish or hot-reload. Show rebuild instructions. On restart recognize a matching published version without duplicating it. A synced draft stays unpublished. Record revision and field IDs without file contents in the local activity log.

## Risks / Trade-offs

A generic version table needs strict schemas and referential checks. Validate the complete snapshot on publication. Never let a preview deliver Slack messages, mutate production memory or call paid providers. Prompt content can influence tool use, so enforce tool permissions outside the model.

## Migration Plan

Land additive authoring helpers and compile fixtures, migrate GTM with graph parity tests, introduce catalog migrations and discovery, then enable editing and the React client. Preserve historical step identifiers and provide a compatibility path for runs created before snapshots. Roll back publications by restoring a compatible snapshot. Disable writes before downgrading binaries and retain history.

## Open Questions

None blocking the initial implementation.

## Add surface from agent detail

Developers explicitly declare optional destinations per agent alongside installed transports. They grant no ingress by default. Agent detail separates eligible destinations from current attachments. An authorized editor selects an available destination and reviews a draft. Publication validates the agent, surface, current generation and permissions again. Subsequent messages use the published binding. Conversation identity includes the originating surface and thread. Existing GTM and HR defaults remain unchanged.
