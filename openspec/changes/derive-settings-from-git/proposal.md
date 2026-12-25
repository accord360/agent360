# Settings from Git

## Why

Published database overrides can diverge from the SDK project. A verified build needs one complete settings snapshot that can be indexed again without changing running behavior.

## What Changes

- Derive immutable, searchable settings and component versions from a verified Git build.
- Separate indexing from activation. Detect unauthorized overrides and rebuild derived data without rewriting live state.
- Preserve the distinction between an authored definition, a use of that definition and a supporting file when building database indexes and Studio totals.
- Index table schemas, workspace limits and sandbox policies with the consumers that depend on them. Keep business rows and job contents outside the release catalog.

## Capabilities

### New Capabilities

- `git-settings-snapshots` — Index a change from four to eight model calls, keep four active and reproduce both versions from their verified manifests.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Application and PostgreSQL catalogs, manifest ingestion, authorized Studio reads and rebuild tests.

**Depends on** — [Workspace selection and storage](../archive/2026-12-25-scope-workspace-project-storage/proposal.md)
