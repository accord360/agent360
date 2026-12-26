# Reviewed release activation

## Why

Git review, a verified build and run-level identity must agree before a linked deployment can accept traffic. Existing installations also need a safe way to reconcile database overrides.

## What Changes

- **BREAKING** for linked projects only. Activate only a verified build of the reviewed integrated commit, with its exact settings snapshot.
- Reconcile existing overrides and drafts before cutover. Prove local, self-hosted and managed behavior with offline GTM fixtures.
- Verify the typed GTM project from a clean checkout, including its component hierarchy, two business tables and optional isolated report workflow.

## Capabilities

### New Capabilities

- `release-provenance` — Deploy a reviewed change, resume a previous approval and roll back without mutating Git history or repeating effects.
- `project-source-review` — Enforce Git authority on linked projects and preserve legacy behavior on unlinked installations.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Trusted build and deployment services, startup policy, migration tools and integrated acceptance tests.

**Depends on** — [Settings from Git](../archive/2026-12-25-derive-settings-from-git/proposal.md), [Remote Git reviews](../archive/2026-12-26-submit-studio-git-reviews/proposal.md), [Run identity and rollback](../archive/2026-12-26-pin-run-release-identity/proposal.md)

## Implementation order

The local GTM prompt round trip is complete. Step 2 completed the typed SDK declaration, GTM migration and Studio grouping. Step 3 completed workspace selection and project storage. Step 4 completed Git-derived settings and snapshot comparisons. Step 5 completed Studio project connections. Step 6 completed remote Git reviews. Step 7 completed run identity and rollback. Continue with reviewed release activation in step 8. Each row owns its own requirements, design and checklist. The last row is the original change, narrowed to rollout and end-to-end verification. The previous 42 task numbers are included for traceability. Task totals include the new project and reporting checks. The final column preserves the original planning references only.

| Order | Change | Depends on | Tasks | Previous task IDs |
| --- | --- | --- | --- | --- |
| 1 | [Local Studio edits](../archive/2026-12-25-edit-studio-projects-locally/proposal.md) · [Tasks](../archive/2026-12-25-edit-studio-projects-locally/tasks.md) | Completed | 10 | 1.1, 1.2, 1.3, 1.5, 2.2, 2.3, 2.4, 2.7, 2.5, 2.6 |
| 2 | [SDK component sources](../archive/2026-12-25-standardize-sdk-component-sources/proposal.md) · [Tasks](../archive/2026-12-25-standardize-sdk-component-sources/tasks.md) | Completed | 22 | 1.4, 2.1, 2.8, 2.9 |
| 3 | [Workspace selection and storage](../archive/2026-12-25-scope-workspace-project-storage/proposal.md) · [Tasks](../archive/2026-12-25-scope-workspace-project-storage/tasks.md) | Completed | 13 | 1.6, 1.7, 2.10, 4.10, 6.5 |
| 4 | [Settings from Git](../archive/2026-12-25-derive-settings-from-git/proposal.md) · [Tasks](../archive/2026-12-25-derive-settings-from-git/tasks.md) | Completed | 8 | 4.1, 4.7, 4.9 |
| 5 | [Studio project connections](../archive/2026-12-26-connect-studio-project-sources/proposal.md) · [Tasks](../archive/2026-12-26-connect-studio-project-sources/tasks.md) | Completed | 11 | New source connection scope |
| 6 | [Remote Git reviews](../archive/2026-12-26-submit-studio-git-reviews/proposal.md) · [Tasks](../archive/2026-12-26-submit-studio-git-reviews/tasks.md) | Completed | 7 | 3.1, 3.2, 3.3, 3.4, 3.5 |
| 7 | [Run identity and rollback](../archive/2026-12-26-pin-run-release-identity/proposal.md) · [Tasks](../archive/2026-12-26-pin-run-release-identity/tasks.md) | Completed | 9 | 5.1, 5.2, 5.3, 5.4, 4.8, 5.5, 6.3 |
| 8 | Reviewed release activation · [Tasks](tasks.md) | 4, 6, 7 | 10 | 4.2, 4.3, 4.5, 4.6, 4.4, 6.1, 6.2, 6.4 |

The default project preserves the existing eight workflows. The optional ninth demonstrates scoped writes to `leads` and `lead_qualifications` and isolated report generation. Step 2 owns its portable declarations and offline contract tests. Step 3 owns durable storage, migrations, runtime workspaces and sandbox execution. Steps 4–8 consume these contracts. After workspace selection, settings snapshots and repository connections can proceed independently. Remote reviews consume the optional review extension of a connected repository provider. Run identity can use verified fixture snapshots independently of a live Git provider. Keep production Git cutover disabled until the last change passes.
