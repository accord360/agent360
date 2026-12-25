# Design

## Context

The [catalog scope](../../../../packages/core/src/catalog.rs) already includes tenant, project and environment. Storage selection is currently host-driven. Catalog scope alone cannot demonstrate isolation of all runtime data.

## Goals / Non-Goals

Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

Check capabilities on constructed and explicitly supplied stores before admitting work. Inject a mock activation record for compatibility tests so these checks do not depend on a running deployment service. The verified release later records the policy revision.

## Decisions

### Select one project from a repository

A workspace groups independently runnable SDK projects. Each project owns one component root. Use the following proposed fixture layout in a disposable repository. Coding Agents is a second project for isolation tests. A production coding agent and a new runnable example crate are outside this change.

```text
agent360.workspace.toml
apps/gtm-agents/src/agent360_src/{project.rs,storage/,memory/,tables/,workspaces/,sandboxes/}
apps/coding-agents/src/agent360_src/{project.rs,storage/,workspaces/,sandboxes/}
```

The versioned workspace manifest maps stable project IDs to repository-relative roots and SDK application targets. Each root has its own source bindings. Resolve canonical paths against the authorized checkout, reject duplicate IDs, overlapping roots, escapes and ambiguous mappings. Never infer permission from a manifest. Validate the selected project against the host binding. Shared packages contribute to verified build inputs without granting a project editor write access to sibling code. A manifest revision or root change invalidates previous write confirmations.

Expose the same authorized project inventory and resolution logic through Studio's project picker and the CLI. Proposed commands are `agent360 projects list`, `agent360 studio --project coding-agents` and `agent360 run --project gtm-agents`. Preserve the current single-project startup path. At a multi-project root require an explicit selection before editing, running or deploying. A project switch reloads its catalog, credentials context, environment and release without carrying over draft state, active sessions or grants. Retain each project's drafts for its original owner. Never send credentials to the browser.

### Declare storage per project

The current [bootstrap](../../../../packages/adapters/src/bootstrap/storage.rs) can inject run, conversation, memory and Slack stores or share one store. GTM currently selects memory, SQLite or PostgreSQL at launch. Preserve these capabilities. Introduce registered storage declarations under each project's `src/agent360_src/storage/`. Project code owns logical stores, role assignments, provider constraints, durability requirements and retention policy. Environment bindings resolve physical endpoints, namespaces and secret references. Actual data, connection strings and credentials stay outside Git and the public manifest.

| Fixture project | Declared roles | Acceptance boundary |
| --- | --- | --- |
| GTM Agents | Durable runs, conversations, memory and Slack receipts, plus application tables and report artifacts when enabled | Reuse the configured GTM data without sending Slack messages. |
| Coding Agents | Run checkpoints, workspace metadata, patch artifacts and test results | Exercise synthetic files and a test artifact adapter. No access to GTM conversations or receipts. |

List storage alongside other component kinds. Studio shows authorized roles, declared policy, affected users of the store and readiness without disclosing resolved secrets. Both editors produce the same reviewed source changes. Environment provisioning remains a separate operation. Changing a declaration cannot automatically migrate, erase or expose stored data.

Validate required adapters and durability before admitting work. Scope every key, file root, artifact reference and cache by tenant, project, application and environment, including when a physical backend is shared. Reject unsupported isolation and missing required bindings. Never fall back silently to another project's store or to memory. Record the verified policy revision and logical binding identity with each release. Preserve access to the correct version for pending runs under live authorization. Require an explicit migration and recovery plan before incompatible storage changes or rollback.

### Construct one authorized store per selected binding

The SDK component change supplies the portable definition and the factory contract. Each project storage module implements the factory with the reusable SDK adapters. For GTM, `storage/primary.rs` defines the store ID, permitted providers, role assignments, durability, retention and binding references. It constructs the chosen adapter and returns the capabilities consumed by the runtime. Capability flags alone cannot build a store. Keep provider selection and construction out of `project.rs` and `application.rs`.

| Phase | Responsibility | Observable result |
| --- | --- | --- |
| Inspect | Studio and CLI read the compiled definition and authorized consumer links. | No factory calls, opened connections, migrations, secret reads or data access. |
| Validate | The launcher verifies project identity, role references and permitted adapter requirements. Resolve authorized environment bindings only for the selected project. | Invalid selectors, unavailable dependencies and unauthorized bindings stop startup before use. |
| Build | Invoke the selected component with its scoped bindings. It constructs the configured adapter or validates and reuses an explicitly supplied handle. | Exactly one build per distinct logical store binding for this activation. Shared roles use the same handle. Separate bindings remain independent. |
| Bind | Supply scoped capabilities to the declared consumers. Each agent's memory factory builds its policy against the selected store and its approved dependencies. | Missing capabilities fail before publication. No consumer opens an implicit default connection. |
| Release | The launcher owns activation, failure cleanup and shutdown. | Close newly owned handles once, release borrowed references without closing their owner's store and preserve the prior deployment on failure. |

Preserve GTM's supported launch modes. The explicit local fixture profile may use in-memory storage when no persistent selector is supplied. `AGENT360_EXAMPLE_DB` selects SQLite and `AGENT360_EXAMPLE_POSTGRES_HOST` selects PostgreSQL through trusted environment bindings. Reject conflicting selectors. Live Slack requires durable storage. Missing or invalid configuration for a required persistent store cannot select the local fixture. Never log or export connection details, credentials or business values.

A shared physical database can serve independent memory components. Bind the GTM and HR policies by their declared references and scope data by verified caller, agent and applicable conversation or thread within the selected project. Preserve existing history limits and default write behavior. Require an authorized fact store or compatible embedding and vector bindings only when the corresponding feature is enabled. Retention and deletion apply to derived recall data as well. Configuration inspection never reads user memory.

### Resolve project storage and agent resources independently

Use the [SDK declaration](../2026-12-25-standardize-sdk-component-sources/design.md) in each selected root. In the fixture, both `apps/gtm-agents/src/agent360_src/project.rs` and `apps/coding-agents/src/agent360_src/project.rs` can declare a logical store named `primary`. In the actual example the project root is `apps/examples/gtm-agents`. Verify that the selected entry point, application identity and ownership metadata agree. Project discovery reads metadata without instantiating any runtime store.

The migration starts from [GTM’s capability flags](../../../../apps/examples/gtm-agents/src/agent360_src/storage/primary.rs). Replace them with the registered factory and derive flags from its verified capabilities only where legacy interfaces require them. Keep runtime state, application data and derived configuration catalogs logically separate even when backed by the same PostgreSQL installation. The monorepo workspace selects a project. A runtime workspace grants limited artifact access within a selected project and operation.

### GTM business data

Use the public declarations from the SDK change and implement their adapter contract. The following fields define the proposed minimum fixture. IDs are opaque. Enforce scope in keys, unique constraints, references and every read and mutation. Company names are display values and never authorize a lookup or establish identity.

| Table | Fields and constraints |
| --- | --- |
| `leads` | Scoped lead ID, company, created and updated timestamps. A new lead gets a stable ID for the operation. Reuse an existing lead only through an authorized scoped ID. |
| `lead_qualifications` | Scoped assessment ID, same-scope lead reference, unique operation ID, validated seat count and monthly USD budget, estimated monthly USD, qualification decision, next step, source run reference, definition revision and creation time. Retain previous assessments when inputs change. |

Validate typed values and supported constraints before mutation. Persist both records and the operation receipt atomically. Repeating the same operation with the same inputs returns the previous result. Reject reuse of the same operation key with a different input digest. A later, explicitly requested assessment uses a new operation ID. An unauthorized or invalid request leaves no partial lead. Recover from a crash after persistence using the original receipt before scheduling or resuming rendering.

Provide bounded typed operations and separate grants for definition inspection, business-row access, mutation and migration. Never expose arbitrary SQL through the agent or Studio. Render schema versions, relationships, authorized consumers, migration status and a reviewed schema diff in Studio. A source edit produces a proposal. Provisioning and migrations require an authorized operation with compatibility checks, a recovery plan and an audit record. Reject incompatible changes while pinned runs depend on the old schema unless a tested compatible transition exists. A source revert cannot erase business data.

### Isolated rendering and cleanup

Build on [artifact isolation](../../../specs/agent-workspaces/spec.md) and [job limits](../../../specs/sandbox-execution/spec.md). The existing [virtual workspace](../../../../packages/adapters/src/isolation/workspace.rs) and [local sandbox](../../../../packages/adapters/src/isolation/sandbox.rs) provide separate primitives. Verify each adapter's actual capabilities before binding. Never claim host mounts, durable storage or sandbox support from a descriptor alone.

Bind an expiring workspace per authorized operation with a read-only input, an output allowlist, byte and file limits and no access to sibling jobs or repository paths. Use a trusted pinned renderer with CPU, memory and wall-time limits, no outbound network, host mounts, Docker socket, runtime secrets or database connection. Terminate the affected job on timeout or grant revocation and clean up scratch files after cancellation, failure or completion. Keep a validated output under a separately scoped artifact handle and retention policy. Require fresh authorization on retrieval. Test blocked paths, symlinks, output overflow and expiry.

Persist job and artifact receipts keyed to the same operation. A failed render leaves the committed assessment recoverable. Reconcile a completed output after a lost acknowledgement before scheduling another attempt. Verify with synthetic data and an offline renderer, plus an opt-in isolated adapter test. Expose a clear unavailable state when deployment cannot satisfy the declared policy. Never bypass isolation by running the command in the harness process.

## Risks / Trade-offs

Paths and application keys alone cannot isolate tenants. Reject ambiguous roots and backends without enforceable isolation.

## Migration Plan

Preserve standalone launches, the existing Compose volume, schema identities and GTM data. Verify the new factory against disposable populated stores before switching bindings. Reopen histories, pending approvals and receipts under their original scope. Bring each binding online only after a compatibility check. Opening a store never authorizes an incompatible migration.
