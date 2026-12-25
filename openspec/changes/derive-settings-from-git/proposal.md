# Settings from Git

## Why

Published database overrides can diverge from the SDK project. A verified build needs one complete settings snapshot that can be indexed again without changing running behavior.

## What Changes

- Derive immutable, searchable settings and component versions from a verified Git build.
- Separate indexing from activation. Detect unauthorized overrides and rebuild derived data without rewriting live state.

## Capabilities

### New Capabilities

- `git-settings-snapshots` — Index a change from four to eight model calls, keep four active and reproduce both versions from their verified manifests.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Application and PostgreSQL catalogs, manifest ingestion, authorized Studio reads and rebuild tests.

**Depends on** — [Workspace selection and storage](../scope-workspace-project-storage/proposal.md)
