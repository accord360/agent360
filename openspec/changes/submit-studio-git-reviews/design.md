# Design

## Context

The [managed fixture](../../../apps/studio-web/tests/managed.test.ts) exercises a simulated service. Production Studio has no local writer. Repository operations belong behind a trusted server boundary.

## Goals / Non-Goals

Local and remote edits yield equivalent files. Retrying a lost response creates no second review or commit.

Reuse the exact typed edit plan and grant checks from local editing. Require the selected repository and root to match the authorized workspace. Review records can become merged while deployment remains unchanged.

## Decisions

### Consume the repository provider extension

Use the [public source provider contract](../connect-studio-project-sources/design.md) and the already selected installation, repository, immutable revision and project. Implement review writes as an optional provider extension. A customer adapter may supply this extension without Studio changes. Require explicit review support and fresh grants. A source-only connection cannot submit a patch. Keep repository discovery and authentication lifecycle in the connection change.

### Submit the reviewed tree

Self-hosted and managed deployments use a server-side Git adapter with equivalent operations. Read the pinned tree, create a scoped branch and commit only planned paths using an expected-head check. Open a pull or merge request against the protected destination. Record an idempotency key and reconcile branch, commit and review IDs on retries. A partial failure remains pending and cannot activate. Never push to the protected ref or run project hooks in the writer. Keep the production browser bundle free of local filesystem access.

### Enforce trust at each boundary

Check grants on preview, confirmation, branch updates, review, publish, inspection and rollback. Partition temporary workspaces, caches, audit and request keys by tenant and binding. Recheck provider grants on every mutation. Use short-lived server credentials scoped to the authorized installation. A missing capability disables the operation. Validate webhook authenticity, deduplicate deliveries and fetch authoritative provider state independently.

## Risks / Trade-offs

A lost reply can lead to duplicate proposals. Persist intent before submission and reconcile remote state before retry.

## Migration Plan

Enable one repository installation at a time. Disable submissions on provider failure and retain pending records for reconciliation.
