# Remote Git reviews

## Why

Managed and self-hosted editors need to propose the same source changes as a local developer without receiving repository credentials.

## What Changes

- Submit the reviewed patch through a scoped branch and create or update a pull request.
- Reconcile retries, changed heads, provider events and direct developer commits with Studio.
- Review a shared definition and its affected registrations using one SDK plan across local and hosted repositories.
- Include schema and policy diffs, affected consumers and migration impact in the same scoped review.

## Capabilities

### New Capabilities

- `studio-git-reviews` — Local and remote edits yield equivalent files. Retrying a lost response creates no second review or commit.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Studio review state, server-side Git adapters, delivery checks and managed contract tests.

**Depends on** — [Studio project connections](../archive/2026-12-26-connect-studio-project-sources/proposal.md)
