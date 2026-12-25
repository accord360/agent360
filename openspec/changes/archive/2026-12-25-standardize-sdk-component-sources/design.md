# Design

## Context

The [GTM host](../../../../apps/examples/gtm-agents/src/application.rs) binds adapters to the [typed project](../../../../apps/examples/gtm-agents/src/agent360_src/project.rs). [Gemini model choices](../../../../apps/examples/gtm-agents/src/agent360_src/models/gemini_flash.rs) resolve model settings. The project registers agents, tools and individual workflows explicitly and generates the [project map](../../../../apps/examples/gtm-agents/studio.bindings.json).

The initial implementation on this branch moved portable inputs, added [versioned source metadata](../../../../packages/application/src/sources.rs) and enabled scoped local reviews. [Studio](../../../../apps/studio-web/src/api/project-components.server.ts) can group additional kinds, but treats a schema, a binding and an agent as peer entries. The [SDK registry](../../../../packages/application/src/registry.rs) separately describes agents, executors, workflows and tools. Discovery, source ownership and authority to execute are distinct concerns.

The reference is Mastra's [project organization](https://mastra.ai/reference/project-structure) and [central registration](https://mastra.ai/reference/core/mastra-class). Adopt explicit composition and discoverable exports in idiomatic Rust. Agent360 owns the SDK and runtime. The proposed names below illustrate a design, without implying the APIs exist today.

## Goals / Non-Goals

Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

A developer should be able to read an agent definition, follow a typed reference to its implementation and find every authorized use in Studio. New standalone projects and workspace members follow the same convention. Preserve the public APIs for existing applications, Git review boundaries and recoverability of prior releases.

This work does not implement every Mastra feature, require cloud services, add unused component families to GTM or grant execution rights through source access. Define the typed storage export and verify its factory with an offline adapter here. The [workspace and storage change](../2026-12-25-scope-workspace-project-storage/design.md) implements physical provider construction, binding resolution, migration checks and the storage writer.

## Decisions

### One portable project declaration

Use `src/agent360_src/project.rs` for the project's typed composition. It declares the project identity, component exports and their relationships. GTM keeps module wiring in `src/main.rs` and host setup in `src/application.rs`. Its only source subdirectory is `agent360_src/`. The host supplies verified identity, authorized adapter access, credentials, runtime ceilings, recovery and launch options. It delegates construction to the registered components. A model factory returns a model. It cannot install tools or construct unrelated agents as a side effect.

This illustrative excerpt shows a subset of the proposed public SDK. The complete declaration includes all selected definitions and their dependencies.

```rust
// src/agent360_src/project.rs
pub fn project() -> Result<Project> {
    Project::builder("gtm-agents-demo", project_source!("project.rs"))
        .model(models::gemini_flash())
        .storage(storage::primary::storage()?)
        .memory(memory::gtm_memory::memory()?)
        .memory(memory::hr_memory::memory()?)
        .tool(tools::qualify_lead())
        .surface(channels::web())
        .surface(channels::slack())
        .processor(processors::lead_qualification())
        .agent(agents::gtm())
        .step(steps::generate_response())
        .workflow(workflows::gtm_flow())
        .build()
}
```

The agent export selects its prompt, model, memory, tools, processors, limits and surfaces by typed reference. It can reference allowed specialists when the project actually configures delegation. A definition is registered once and referenced many times. The builder validates the entire graph before installing anything. Use ordinary Rust constructors, existing macros and typed references through the public SDK. Avoid implicit filesystem registration because file names cannot validate capabilities or distinguish a fixture from a production definition.

### What a component owns

Today the GTM memory module returns a count, the storage module returns two flags and the trigger exports look up already built triggers. These are migration targets. Apply the same rule to every authored kind, including extensions. The owning module supplies its stable identity, typed inputs, defaults, dependency references, validation and construction. A module may use shared SDK constructors, macros and checked settings. A raw value, untyped map, lookup key or description of an executable cannot satisfy this contract.

1. **Definition.** Each export builds a typed definition from portable inputs. A policy or schema is complete when its typed constraints and dependencies can be validated. A runnable component also supplies its implementation or a factory. An inline node belongs to its workflow. Generated records, fixtures, prompt text, settings and wiring helpers remain support inputs.
2. **Composition.** `project.rs` selects and connects exports. Validate kinds, versions, required capabilities, missing or cyclic dependencies and duplicate identities before any activation. Resolve named references within the project. Reuse a shared definition across placements without reconstructing its policy in the registry.
3. **Activation.** The trusted launcher supplies only the authorized dependencies of each factory. Build stores before dependent memory policies and consumers. Install the assembled graph only after all required builds succeed. Discovery reads compiled metadata and never opens a store, fetches secrets, runs a job or executes project code in Studio.

For GTM, exercise each exported kind outside the main project with test dependencies. Check that the installed instance and generated manifest agree on the owner, identity, version and references. In particular, a trigger module must construct its webhook or schedule from checked settings. A registry can resolve destinations and lifecycle edits, but cannot hand the module a finished trigger to re-export. Keep dynamic Studio-created triggers on the same typed construction path. Preserve rename and retirement behavior.

### Agent memory

Give each agent its own named memory export with a reference to the logical store, history bound, isolation scope, retention and read/write rules. Keep eight recent history entries as the initial bound for each agent. Preserve GTM's verified thread boundary and HR's Web-only access. History length limits model context independently of persisted retention. A shared adapter never implies shared agent state. Resolve the effective policy from the export and expose only authorized policy metadata and relationships to Studio and CLI.

Keep persistent writes disabled by default. Structured working memory requires a typed fact schema, scope and explicit mutation, expiry and deletion rules. Semantic recall requires a compatible embedding model, vector index and bounded retrieval limit. Apply authorization and deletion before ranking. Test enabled behavior with offline adapters and reject missing or incompatible dependencies before any work. Preserve the existing [conversation guarantees](../../../specs/conversation-memory/spec.md) and [vector isolation](../../../specs/vector-retrieval/spec.md).

### Reference GTM layout

| Project-relative source | Owns |
| --- | --- |
| `src/agent360_src/project.rs` | One explicit list of typed registrations with stable project and application identities. |
| `agents/{gtm,hr}.rs` and `agents/prompts/*.md` under the component root | One agent per Rust module, readable policy and dependency selections, exact prompt files. GTM selects Web and Slack. HR remains Web-only. |
| `tools/qualify_lead.rs`, `steps/generate_response.rs` | Typed inputs and outputs, executable behavior, declared effects and a reusable step that accepts a specific agent target at each placement. |
| `workflows/*.rs` | One exported workflow per module. Each owns its graph, inline nodes, targets, edges, limits and approvals. |
| `models/gemini_flash.rs`, `processors/{lead_qualification,verified_follow_up}.rs` | Typed model, qualification guard and grounded follow-up implementations with explicit dependencies. |
| `memory/{gtm_memory,hr_memory}.rs` | Independently built agent memory policies and their store references. |
| `channels/{web,slack}.rs`, `notifications/slack.rs`, `triggers/{daily_capacity,gtm_webhook,lead_import,discount_request}.rs` | Web and Slack channel declarations, notification behavior, webhook and cron definitions. Keep the existing surface keys. A typed registration may reference a checked JSON definition. |
| `storage/primary.rs` | Build the named storage definition and own its adapter factory. Validate the contract with offline dependencies before the workspace change binds physical stores. |
| `settings/defaults.rs`, `settings/*.json`, `triggers/*.json` | Declared portable field values and relationships. Each field has one owner. These files cannot independently register executable code. |
| Test inputs, fixtures, loader functions and compatibility helpers | Supporting files, kept out of authored component groups. Keep portable samples under the root and host-only startup and recovery outside it. |

The table uses paths relative to `src/agent360_src/` after the first row. Scaffold only the used definitions and minimal module wiring. The public extension contract must work for a new kind such as a skill or sandbox policy without an editor release. Never create placeholder components to fill an empty group.

Split the existing workflow registrations without changing external identities.

| Existing source | Target modules under `workflows/` | Stable workflow IDs |
| --- | --- | --- |
| `gtm.rs`, `hr.rs` | `gtm_flow.rs`, `hr_flow.rs` | `gtm-flow`, `hr-flow` |
| `pipeline.rs` | `lead_intake.rs`, `demo_follow_up.rs`, `batch_follow_up.rs` | `lead-intake`, `demo-follow-up`, `batch-follow-up` |
| `showcase.rs` | `capacity_plan.rs`, `lead_audit.rs`, `discount_review.rs` | `capacity-plan`, `lead-audit`, `discount-review` |

### Reference workflow for project data and isolated work

Keep the existing eight workflows available by default. Explicitly enabling the GTM reporting example adds a ninth workflow, `lead-qualification-report`. The opt-in selection belongs to the reviewed project declaration. A build with the reporting example disabled may expose its source as inactive. Neither listing a file nor enabling a capability at the host registers a new workflow.

| Proposed source under `src/agent360_src/` | Typed definition | Purpose |
| --- | --- | --- |
| `tables/leads.rs` | `leads` | Project-owned lead records with stable opaque IDs. |
| `tables/lead_qualifications.rs` | `lead_qualifications` | Assessments related to a lead and a specific authorized operation. |
| `workspaces/lead_reports.rs` | `lead-reports` | A runtime workspace with a scoped input mount, bounded output area and expiry. |
| `sandboxes/report_builder.rs` | `report-builder` | Approved offline renderer, resource limits, restricted mounts and denied outbound traffic. |
| `workflows/lead_qualification_report.rs` | `lead-qualification-report` | Explicitly authorized qualification, persistence and isolated report steps. |

Use typed exports and the same project registration path as other components. The reporting workflow consumes validated synthetic lead input in tests. Call the existing pure qualification logic or reuse the already verified assessment for the same authorized operation. Persist the lead and result together through scoped table handles. Record completion before scheduling rendering. Give the renderer only a minimal authorized input file, never database credentials, the checkout, an entire conversation or a general shell tool. Return an authorized artifact handle. Resuming a failed render uses the stored assessment and the same logical operation ID.

Ordinary GTM and HR chat, the existing qualification tool and Studio discovery remain free of these additional writes and jobs. The SDK change owns public declarations, the workflow and in-memory contract fixtures. The [storage change](../2026-12-25-scope-workspace-project-storage/design.md) owns durable bindings, migrations, execution adapters, quotas, cleanup and isolation tests. Keep Git schemas separate from business rows and runtime files. A workspace manifest selects projects in a monorepo. A runtime workspace scopes files for a job inside the selected project.

### Derive an index from the same registrations

A definition declares kind, stable project-scoped ID, version, public contract, typed references, owner files and allowed writer or read-only reason. Track a reusable step by definition identity and each use by workflow and node ID. Keep inline steps addressable within their parent. A filename change preserves identity. A retired identity stays available to its historical release.

The SDK produces a deterministic, versioned index from these declarations and explicit source annotations. Treat `studio.bindings.json` as a generated compatibility format during migration. Replace hand-maintained copies of registration keys with generated paths and ownership. A trusted build binds canonical relative paths, input digests and resolved relationships to the compiled registry. Exclude the generated index from its own digest inputs. Verify the same commit produces the same public graph in a clean build. Environment-specific clients and secret values remain separate.

Expose a reproducible generation and check command. On a supported structural edit, compute the expected index delta from the typed plan, review the registration and source changes together and verify regeneration in the isolated build. A prompt-only edit retains its single-file diff when ownership is unchanged. Keep content digests in build evidence so an unchanged mapping needs no routine edit. When a writer cannot update all required files safely, explain the limitation and leave the checkout untouched. Repository discovery and the writer never run project code.

### Studio and CLI views

| View | Show | Count rule |
| --- | --- | --- |
| Project components | Agents, workflows, reusable steps, tools, surfaces and other explicitly registered typed definitions, including non-executable resources. | Count each permitted definition once. Show reference sites and inline nodes on the owning definition. |
| Configuration and relationships | Prompts, limits, model selections, tool assignments, route targets, channel bindings, schema fields and step placements. | Link to the source owner and affected users. Never inflate definition totals. |
| System and development | SDK-provided resources, generated schemas, loader metadata, examples, fixtures and recovery-only entries. | Separate diagnostic inventory with explicit reasons for unavailable actions. |

Use the same classification and identities in the CLI and Studio. Retain the original five groups and existing editor deep links. Match authorized keys and files in search, provide links in both directions and preserve URL filters. Filter before counts, links and paths. A prompt-only user may review Markdown while an authorized author can use declared Rust and JSON writers. A file or folder name cannot grant edit or run permissions.

### Map editor operations to source

| Editor operation | Reviewed changes |
| --- | --- |
| Agent instructions | Update the declared Markdown file, such as `src/agent360_src/agents/prompts/gtm.md`. |
| Models, limits, memory policy, tool assignments, surfaces and step contracts | Write only declared portable settings in the project format, such as GTM's migrated `src/agent360_src/settings/studio.json`. Keep connection secrets external. |
| Agents, tools, steps, workflows and triggers | Review the explicit Rust definition, registrations, references and mapping together. Include shared owners, workflow edges and recovery consequences. |
| Storage and data tables | Review logical roles, schema, references, retention and migration impact separately from business rows. No automatic schema execution. |
| Runtime workspaces, skills, sandbox policies and future resource types | Require the project to register a versioned descriptor and expose an approved writer before editing. Keep live sessions, grants and job files outside the definition. |
| Create, rename, retire or restore | Plan all affected files and registrations together. Require reviewed reference updates, retain prior identities for history, and block unsupported transformations with an explanation. |

Local browser plans require explicit import into a scoped draft with a known base. Show affected files before confirmation. Only registered definitions in a successfully built and explicitly selected project can execute. Source editing never grants access to invoke a tool or publish a release.

## Risks / Trade-offs

User edits can span several registrations. Block the whole plan if an owner is missing or inaccessible.

## Migration Plan

1. Capture the current GTM fixture keys, step placements, owners, effective prompts and outcomes before moving any files. Retain prior binaries for recovery.
2. Migrate each definition and its callers in one revision. Keep the existing `settings/agent-defaults.json` and `settings/studio.json` values. Reject competing legacy files at `src/agent-defaults.json` or `src/studio.json`. Migrate the four declarative triggers and keep their existing IDs and routes.
3. Compare the generated index with legacy mappings, report disagreements and reject duplicate or unresolved owners. Support legacy reads until the new declaration is verified. Invalidate stale write confirmations and preserve drafts for comparison.
4. Build a fresh standalone project with the public SDK, then repeat with GTM. Compare CLI, harness and Studio and run offline qualification, follow-up, Slack isolation, workflow, approval and recovery fixtures. Update SDK authoring, GTM and Studio documentation together.
