# Proposal

## Why

An author can read `tools/qualify_lead.rs` and understand a tool, its contract and its tests. Following an agent or step still requires tracing registration adapters, generic graph code and historical recovery through application files.

## What Changes

- Make one named, typed Rust declaration with adjacent tests the documented starting point for every authoring family. Keep explicit builders equivalent. Migrate supported callers with documented version boundaries. Ship a migration guide and an independently compiled first project.
- Keep component defaults and business decisions with their definitions. Keep `project.rs` to named SDK and local selections plus inline `triggered_workflow(trigger_name => workflow_name)` pairs. Distinguish explicitly selected SDK user message, user action, webhook and cron types from configured triggers and their workflow destinations. Each consumer references its dependencies by kind and name. Workflows own graph control. Remove the duplicate route map and show both directions from the same reviewed pair. Move framework wiring and retired versions out of normal project authoring.
- Explicitly select typed Conditional, Parallel, Collect, For Each and Iterate control steps and compose them inside workflows. Use one `workflow(...)` selection for ready and deferred workflows. Unify step and storage selection, keep source bookkeeping internal and replace the project-level agent configuration closure with agent-owned references to shared defaults.
- Declare `qualify_lead` once as `authoring::Tool<I, O>`. Use Tool in Studio for both agents and workflows. Select `authoring::McpServer` with `mcp_server` and label one item MCP Server in the MCP Servers collection. Bind it directly by name as a GTM tool and an intake step. Support the reverse direction without requiring a function intermediary. **BREAKING** for new calls to the retired one-step workflow and internal function. Provide an explicit migration for callers and retain historical identity.
- Remove unused SDK and example paths, migrate required behavior and stored work, then delete superseded loaders, mappings, recovery code and fixtures when safe. Block removal on unresolved consumers.
- Let the selected Slack channel own its typed incoming message event and optional customization. Reference the selected USER_MESSAGE type without a second Slack-specific event entry. Select named AgentMemory in the project, reference it from the agent and configure short-term history and optional long-term knowledge in the memory declaration. Derive Recall and Store independently for authorized long-term reads and writes from the agent's bound memory, without manual tool entries. Show one GTM and one HR agent, a verified intake binding, named storage, tables, memory and channels, typed reusable steps, SDK Call Agent and separate delivery. Use `Sandbox` in Rust and Studio, with `#[sandbox]` and `sandbox` selection. Keep reporting opt-in and limit sandbox use to rendering. The previous SDK type name is retired without an alias as an explicit **BREAKING** rename.
- Align Studio wording, discovery, previews and Git review with source ownership while retaining supported keys, historical evidence and authorization boundaries.
- Launch the declared project through a single SDK entry point without a required `application.rs`, duplicate module tree or app-written CLI and settings bootstrap. Offer a default server and an optional host adapter over the same compiled project, with typed configuration, custom routes, middleware, trusted context, authentication and telemetry. Select a named Observability configuration in `project.rs`. The SDK manages correlation, redaction, export and shutdown on both hosts. Review the design against Mastra docs and versioned source tests.

## Capabilities

### New Capabilities

None. Extend the existing component contracts.

### Modified Capabilities

- `component-authoring` — consistent declarations, typed graph operations, handler boundaries, migration and public examples.
- `sdk-component-sources` — resource exports, source ownership, deterministic review and report discovery by identity.
- `example-app-organization` — GTM layout, workflow migration, channel policy, processors and compatibility boundary.
- `sdk-builtins` — one explicitly selected Call Agent operation with safe effect and recovery rules.
- `sdk-messaging-steps` — clarify opt-in selection, generation and notification routing while retaining historical delivery.
- `studio-configuration` — use author-facing terms and distinguish shared definitions, placements and runtime resources in context.
- `application-launcher` — one-call startup, deterministic project selection and deployment-aware initialization.
- `public-api` — portable hosting, protected custom routes, request isolation and middleware behavior.
- `platform-observability` — host-independent telemetry options and lifecycle with bounded, redacted diagnostics.

## Impact

Depends on [add-named-model-profiles](../2026-12-27-add-named-model-profiles/proposal.md) for profile resolution, provider evidence, snapshots and editor eligibility. This change owns the authoring vocabulary, `model_profiles/` layout and consuming examples. It adds no parallel model catalog.

Affects Rust SDK exports, macros, application and adapter lowering, starter templates, GTM, Studio, source review, release fixtures and documentation. Preserve supported contracts and pinned behavior. Removing supported exports requires the declared breaking release and a verified migration. No new provider integrations, live sends or automatic retargeting of pinned runs. See [design](design.md) and [tasks](tasks.md).
