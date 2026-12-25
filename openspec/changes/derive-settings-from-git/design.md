# Design

## Context

The [application catalog](../../../packages/application/src/catalog.rs) reconciles registered defaults with existing overrides. The [PostgreSQL store](../../../packages/storage/src/catalog.rs) has component revisions, edges and generations. These do not yet verify Git provenance.

## Goals / Non-Goals

Index a change from four to eight model calls, keep four active and reproduce both versions from their verified manifests.

Accept a verified manifest as input. Use an offline fixture verifier and controlled active pointer for tests. The final release change owns actual approval checks, builds and activation.

## Decisions

### Register once and project each component into storage

Keep the Rust SDK registration graph authoritative for what can execute. Generate a deterministic, schema-versioned public manifest from that graph and the reviewed source map at build time. Include stable kind and key, version, typed settings, public contracts, dependency keys, configuration digest and source references. Resolve any referenced component in the same project revision. Explicitly describe shared owners and which fields have safe writers. An executable without an editable file still gets a descriptor and a read-only reason. Reject missing required declarations, duplicate identities, unresolved edges and mismatched build evidence.

| Owner | Data | Recovery |
| --- | --- | --- |
| Git project | Rust implementations, registration, workflow topology, prompt Markdown, portable typed settings and secret references | A clean checkout plus the pinned toolchain reproduces the portable definitions. |
| Trusted artifact storage | Binary or image, verified build manifest and component snapshot digest | Fetch by verified immutable identity. Retain while referenced. |
| Database catalog | Immutable, searchable component specifications, revisions, edges, source locations and release membership | Re-index from the verified manifest. Rebuilding an index cannot change active behavior. |
| Deployment database | Project binding, scoped draft bases, review identifiers, environment activation history, run pins, grants and audit | Back up and restore separately. A Git checkout cannot reconstruct runtime state. |
| Runtime stores | Conversations, approvals, pending work, receipts, memory and diagnostics | Preserve their retention, access checks and recovery paths during source changes. |
| Secret manager | Actual credentials and installation access | Resolve scoped references at use and honor revocation. |

Use the existing catalog boundaries for component versions, edges and snapshots. Associate immutable membership with tenant, project, application, repository identity, project path, full commit and verified build. Isolate environment bindings, visibility and active pointers. Reuse unchanged component versions only within the permitted scope. Include approved configuration such as prompt text only under its field-level access policy. Exclude executable source bodies, resolved secrets, host paths and user data from the derived catalog. For storage without a persistent catalog, expose read-only discovery and an explicit capability gap. Never invent a durable deployment.

Prepare and validate an entire snapshot before marking it ready. Retry the same build idempotently. Conflicting contents for the same identity fail verification. Missing or removed keys disappear from the next snapshot without deleting historical membership. Compare snapshot digests at worker admission. Store activation, snapshot reference and audit atomically under an expected predecessor. If a backend cannot enforce this, refuse activation. Keep the prior release available during indexing, validation or retrieval failures.

### Define exactly what the database holds

1. Read the approved project manifest and source defaults at the reviewed commit. Validate each typed value against its public contract. Use one declared portable owner per field. A mapped optional override replaces its SDK default. Removal falls back only to that declared default. Never merge in a prior database override.
2. Canonicalize non-secret values and references, retaining each field's component key, owner, schema version and origin. Bind each immutable settings revision to the release manifest and full commit. Reuse identical content only inside the same authorized scope. Keep field visibility separate from source read access.
3. Insert the candidate, component membership, edges and settings as one complete revision. A repeat import of identical evidence returns the same logical result. Reject unexpected differences and expose no partial rows. Catalog readers see the selected revision unless they explicitly request an authorized candidate or historical revision.
4. Return the verified snapshot identity to the activation service. It compares the expected predecessor and commits the active pointer and audit together. A run reads the pointer once at admission. Independent environments can select different revisions of the same project.
5. Keep draft edits, approvals, conversations, receipts and audit records in separately recoverable operational storage. Secret values stay with the environment. Current authorization, safety ceilings and emergency stops still apply. Show any stricter effective limit separately from the reviewed value, with a safe reason.

| Event in a synthetic call-limit test | Candidate | Active | Existing run A | Existing run B |
| --- | --- | --- | --- | --- |
| Admit A on the first release | — | 4 | 4 | — |
| Save and merge an edit to 8 | — | 4 | 4 | — |
| Index verified build B | 8 | 4 | 4 | — |
| Activate B and admit a new run | — | 8 | 4 | 8 |
| Reactivate the first release | — | 4 | 4 | 8 |

These values are portable configuration in a fixture. A stricter environment ceiling can still reduce the effective budget. The snapshot suite tests the selector with fake activation records. Run admission and the real deployment transition have separate owners.

### Keep one definition and all of its uses

Import the [typed project declaration](../archive/2026-12-25-standardize-sdk-component-sources/design.md) through its verified public manifest. Key each logical definition by scoped project, kind and stable ID. Keep the component revision separate from its release-specific source location. Record typed edges with the owning workflow, placement ID, target, approval and effect where applicable. Do not fold distinct uses together or duplicate the shared implementation per placement.

For GTM, index `generate-response` once with separate GTM and HR placements. An approval change in GTM produces a new owning workflow revision. An unchanged shared step remains reusable. Store generated schemas, loader metadata, settings and bindings with their proper classification. Compute visible groups and totals after applying permissions. Validate the complete candidate before publishing a searchable index.

Persist the versions and non-secret contracts of `leads`, `lead_qualifications`, `lead-reports` and `report-builder`. Resolve table references and workflow edges within the candidate release. A schema or policy edit changes the candidate digest. Inserting a lead, rendering a report or expiring a scratch file cannot change that digest. Operational records and migration history remain separately recoverable.

## Risks / Trade-offs

A partial catalog can mix settings across commits. Stage all edges and descriptors and verify their digest before exposing a candidate.

## Migration Plan

Populate candidate records alongside the existing catalog. Keep legacy history and separate runtime backups. Never treat reconstruction as an activation.
