# Proposal

## Why

Today a Studio publication can change runtime behavior without changing Git, and local source sync requires a separate action. Teams need one reviewable project history and a way to identify exactly what ran across local, self-hosted and managed environments.

## What Changes

- Bind each project to a repository, project directory and protected integration branch. Git owns executable Rust steps, workflow definitions, prompt files and portable non-secret settings.
- Use the same project mappings for local working-tree diffs and authorized remote review branches. Developers can pull merged changes with ordinary Git. Keep executable changes in compiled code.
- Publish only verified builds of reviewed commits. Pin each run to its repository, full commit, artifact digest, release and configuration revision. Label dirty local builds and preserve historical uncertainty.
- **BREAKING** for projects switching to Git authority only. Direct database publication, startup override precedence and direct restore can no longer change the running project independently. Preserve drafts, immutable runtime snapshots, run records and audit history in storage.
- Detect conflicts, prevent cross-tenant access and secret capture, support rollback, and prove both directions with the GTM example.

## Capabilities

### New Capabilities

- `project-source-review` covers project ownership, equivalent Studio edits, branch review, migration and conflict handling.
- `release-provenance` covers reviewed builds, activation, run identity, drift detection and rollback.

### Modified Capabilities

None. Existing unlinked applications keep their publishing and optional local sync behavior. The new contracts apply when a project binds to Git, with explicit provenance status for legacy and local executions.

## Impact

Studio, its development writer, the administration API, deployment adapters, SDK build metadata, runtime admission and recovery, storage migrations, run inspection and GTM acceptance fixtures are affected. Operators need scoped Git access and trusted builds. No particular repository provider, CI vendor or hosting platform is required.
