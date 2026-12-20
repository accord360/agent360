# Proposal

## Why

A GTM developer must coordinate positional references, policy sets and routing tables to expose one agent. Studio has only view data, leaving analysts without a way to inspect or safely change deployed behavior.

## What Changes

- Add authorized, previously unattached surfaces from agent detail through the same reviewed publication lifecycle. Preserve existing agent defaults.

- Compose named tools and typed workflow steps directly. Derive runtime wiring and Studio metadata from one declaration.
- Declare Web and Slack directly in src/agents/gtm.rs and Web alone in src/agents/hr.rs. Retire the example’s surface helpers. Keep replies in the originating conversation and defer cross-surface sharing. Share connections across eligible agents and retain independent webhook and scheduled triggers.
- Publish authenticated application discovery at server startup. Add a React web client using TanStack Start, Bun, Tailwind CSS and the shared shadcn/ui components from @accord360/ui with a versioned editor for all component types, with field-level editing permissions.

- Persist the entire component catalog, dependencies, schemas and configuration versions in PostgreSQL. Seed the first prompt and defaults from developer code. Preserve analyst publications on restart and redeploy.

- Provide an explicit local Studio action to sync selected configuration revisions into reviewable developer source files.

- Use one Studio for local development, self-hosted administration and managed workspaces. Add run and trace exploration and capability-gated agent and workflow creation. Prove managed behavior with contract fixtures until the platform is available.

- Instrument every accepted trigger execution with OpenTelemetry logs, traces and metrics. Start one trace per distinct message or triggered root run. Keep retries, child work and resumed execution correlated to that trace.

- Expose the complete developer-facing telemetry vocabulary in agent360_sdk::telemetry for custom instrumentation, dashboards and queries.

## Capabilities

### New Capabilities

- `studio-configuration` covers runtime discovery, editing, activation and the web client.

### Modified Capabilities

- `platform-observability` adds per-trigger OpenTelemetry and scoped signal retrieval for Studio.

- `component-authoring` gains direct composition and agent-owned bindings.
- `example-app-organization` delegates component configuration to owning modules while keeping a central index.

## Impact

Builds on simplify-agent360-api. Affects SDK, macros, application registry, storage, adapter startup, GTM and apps/studio-web. Existing Rust APIs, run IDs and chat contracts remain supported. No Rig or Mastra runtime dependency.
