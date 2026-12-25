# SDK component sources

## Why

A developer opening GTM should see what each agent uses, how a workflow runs and where the project registers it. The first migration made sources reviewable, but the browser still groups definitions, relationships and support files together. A file mapping alone cannot explain which behavior the harness uses.

## What Changes

- Move portable GTM definitions under the SDK component root and validate ownership against a build manifest.
- Generate typed edits for existing and new components, including all files and registrations affected by a shared change.
- Make GTM the reference for Rust SDK projects. Compose named, typed exports in one project declaration, keep environment resolution in the application host and preserve existing component IDs.
- Require each authored component to define and build its own typed SDK export. The project composes those exports. The host supplies trusted bindings and starts the validated project.
- Give GTM and HR independent memory definitions with explicit history, scope, retention, writes and storage references. Keep structured working memory and semantic recall opt-in.
- Split bundled GTM workflows and extract reusable processors, models, memory and project policies. Keep fixtures, loading helpers and historical implementations out of component listings.
- Derive the source index from explicit registrations and their ownership metadata. Present authored definitions, configuration and relationships, and system and development details separately in Studio.
- Prove the convention by adding a tool to a clean project through the public SDK, inspecting its authorized use in Studio and reviewing the same project files in Git.
- Declare typed runtime workspaces, sandbox policies and project data tables. Add an opt-in GTM qualification report workflow using `leads` and `lead_qualifications`, with explicit activation and an offline fixture.

## Capabilities

### New Capabilities

- `sdk-component-sources` — Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

### Modified Capabilities

- `example-app-organization` — Align GTM channel paths and component-owned construction with SDK composition and trusted launcher startup. Preserve unlinked applications and existing surface identities.

## Impact

Public SDK authoring and scaffolding, project validation, GTM layout, generated source metadata, Studio navigation, typed writers and offline integration tests. This change defines the component construction contract and verifies it with offline adapters. The [workspace change](../2026-12-25-scope-workspace-project-storage/proposal.md) implements environment-bound storage factories, durable bindings and migration checks.

**Depends on** — [Local Studio edits](../2026-12-25-edit-studio-projects-locally/proposal.md)
