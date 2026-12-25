# Design

## Context

The [GTM component module](../../../apps/examples/gtm-agents/src/agent360_src.rs) checks a fixed folder inventory. The [project browser](../../../apps/studio-web/src/api/project-components.ts) recognizes five kinds. [Bindings](../../../apps/examples/gtm-agents/studio.bindings.json) identify configured paths.

## Goals / Non-Goals

Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

Migrate a component and its file owners in the same revision. Use the existing five Studio groups as a minimum and discover other registered kinds from descriptors. The registry validates ownership for storage too. The workspace change supplies its specific schema and writer.

## Decisions

### Standardize the GTM harness inputs

Today [the host](../../../apps/examples/gtm-agents/src/application.rs) still declares the GTM webhook, approved model choices and portable settings. The [module wiring test](../../../apps/examples/gtm-agents/src/agent360_src.rs) fixes the tree to five folders, and Studio filters project results to five kinds. Replace that closed list with checks against the project's registered kinds and their explicit file owners. Make this example the baseline for new SDK projects.

- Under `src/agent360_src/`, keep `agents/` exclusively for modules exporting an agent and their `prompts/`. Keep workflow topology in `workflows/`, reusable steps in `steps/`, tools in `tools/` and surface declarations in `surfaces/`. Map inline steps to their owning workflow and disclose every affected owner before a shared edit.
- Group explicit webhook and schedule definitions under `triggers/`, their project routes and tool or channel assignments under `bindings/`, and approved model choices and portable policies under `models/` and `policies/` as applicable. Include notification declarations, non-secret connection definitions and project-provided Studio test inputs. Give skills, sandbox policies, processors and further project-defined kinds their own registered sources when used. Avoid empty placeholders and duplicate copies of SDK built-ins.
- Move `src/agent-defaults.json` and `src/studio.json` into `src/agent360_src/settings/`. Update all Rust includes, declared writers, tests and file references together. Preserve effective values and existing component IDs. Each editable field has exactly one project owner. A migration must flag conflicting old and new values for review.
- Move GTM storage role selection and portable requirements into registered `storage/` definitions. The central application index may assemble typed exports, supply actual provider clients and resolve installation resources. Keep executable launch, CLI, storage adapters, credentials, transport setup, deployment-specific limits and release recovery plumbing outside. Keep `src/agent360_src.rs` as module wiring and `studio.bindings.json` as a source index. Neither should supply independent behavioral defaults.
- Compare the exported SDK manifest with harness registration, Studio mappings and the authorized component tree. Fail validation on missing or ambiguous project owners, duplicate defaults or undeclared outside paths. Show every permitted project kind with its file, usages and review action, including inline components. Show SDK-owned or system-managed entries as references with a reason when read-only. Require the same checks for local and managed editing.

### Map editor operations to source

| Editor operation | Reviewed changes |
| --- | --- |
| Agent instructions | Update the declared Markdown file, such as `src/agent360_src/agents/prompts/gtm.md`. |
| Models, limits, memory policy, tool assignments, surfaces and step contracts | Write only declared portable settings in the project format, such as GTM's migrated `src/agent360_src/settings/studio.json`. Keep connection secrets external. |
| Agents, tools, steps, workflows and triggers | Review the explicit Rust definition, registrations, references and mapping together. Include shared owners, workflow edges and recovery consequences. |
| Storage | Review project storage declarations, role references and retention changes. Render required migration checks separately from the source diff. |
| Skills, sandbox policies and future resource types | Require the project to register a versioned descriptor and expose an approved writer before editing. Keep live sessions, grants and job files outside the definition. |
| Create, rename, retire or restore | Plan all affected files and registrations together. Require reviewed reference updates, retain prior identities for history, and block unsupported transformations with an explanation. |

Local browser plans require explicit import into a scoped draft with a known base. Show affected files before confirmation. A draft becomes executable only through SDK registration and a successful build. Source editing never grants access to invoke a tool or publish a release.

## Risks / Trade-offs

User edits can span several registrations. Block the whole plan if an owner is missing or inaccessible.

## Migration Plan

Keep a migration map for existing paths. Verify the fixture catalog before switching paths and retain previous compiled releases for recovery.
