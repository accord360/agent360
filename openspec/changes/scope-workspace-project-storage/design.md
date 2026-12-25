# Design

## Context

The [catalog scope](../../../packages/core/src/catalog.rs) already includes tenant, project and environment. Storage selection is currently host-driven. Catalog scope alone cannot demonstrate isolation of all runtime data.

## Goals / Non-Goals

Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

Use capability checks against injected stores before opening an environment. Inject a mock activation record for compatibility tests so these checks do not depend on a running deployment service. The verified release later records the policy revision.

## Decisions

### Select one project from a repository

A workspace groups independently runnable SDK projects. Each project owns one component root. Use the following proposed fixture layout in a disposable repository. Coding Agents is a second project for isolation tests. A production coding agent and a new runnable example crate are outside this change.

```text
agent360.workspace.toml
apps/gtm-agents/src/agent360_src/storage/
apps/coding-agents/src/agent360_src/storage/
```

The versioned workspace manifest maps stable project IDs to repository-relative roots and SDK application targets. Each root has its own source bindings. Resolve canonical paths against the authorized checkout, reject duplicate IDs, overlapping roots, escapes and ambiguous mappings. Never infer permission from a manifest. Validate the selected project against the host binding. Shared packages contribute to verified build inputs without granting a project editor write access to sibling code. A manifest revision or root change invalidates previous write confirmations.

Expose the same authorized project inventory and resolution logic through Studio's project picker and the CLI. Proposed commands are `agent360 projects list`, `agent360 studio --project coding-agents` and `agent360 run --project gtm-agents`. Preserve the current single-project startup path. At a multi-project root require an explicit selection before editing, running or deploying. A project switch reloads its catalog, credentials context, environment and release without carrying over draft state, active sessions or grants. Retain each project's drafts for its original owner. Never send credentials to the browser.

### Declare storage per project

The current [bootstrap](../../../packages/adapters/src/bootstrap/storage.rs) can inject run, conversation, memory and Slack stores or share one store. GTM currently selects memory, SQLite or PostgreSQL at launch. Preserve these capabilities. Introduce registered storage declarations under each project's `src/agent360_src/storage/`. Project code owns logical stores, role assignments, provider constraints, durability requirements and retention policy. Environment bindings resolve physical endpoints, namespaces and secret references. Actual data, connection strings and credentials stay outside Git and the public manifest.

| Fixture project | Declared roles | Acceptance boundary |
| --- | --- | --- |
| GTM Agents | Durable runs, conversations and Slack receipt storage | Reuse the configured GTM data without sending Slack messages. |
| Coding Agents | Run checkpoints, workspace metadata, patch artifacts and test results | Exercise synthetic files and a test artifact adapter. No access to GTM conversations or receipts. |

List storage alongside other component kinds. Studio shows authorized roles, declared policy, affected users of the store and readiness without disclosing resolved secrets. Both editors produce the same reviewed source changes. Environment provisioning remains a separate operation. Changing a declaration cannot automatically migrate, erase or expose stored data.

Validate required adapters and durability before admitting work. Scope every key, file root, artifact reference and cache by tenant, project, application and environment, including when a physical backend is shared. Reject unsupported isolation and missing required bindings. Never fall back silently to another project's store or to memory. Record the verified policy revision and logical binding identity with each release. Preserve access to the correct version for pending runs under live authorization. Require an explicit migration and recovery plan before incompatible storage changes or rollback.

## Risks / Trade-offs

Paths and application keys alone cannot isolate tenants. Reject ambiguous roots and backends without enforceable isolation.

## Migration Plan

Preserve existing standalone launches and GTM data. Bring each new storage binding online only after an explicit compatibility check.
