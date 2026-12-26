# Design

## Context

`packages/application/src/dispatch.rs` separates `VerifiedCaller` and `TriggeredWorkflow`. Existing surface identity links, authorization grants and run release pins are foundations. `packages/adapters/src/connections.rs` currently keys an in-memory grant by subject and service. Multiple saved accounts and execution policy per route need explicit support.

## Goals / Non-Goals

**Goals** — Make execution authority predictable from the triggering binding through every child and resume. Use the service manifest from change 4.

**Non-goals** — No tenant-wide default identity, ambient environment credentials for project services or authorization flow UI. Change 6 handles user waits.

## Decisions

### Choose on the trigger

Add a required policy enum to the triggered workflow builder. User derives its subject from trusted verified ingress. System names a designated service principal and environment-scoped logical service slots. Resolve slots to exact opaque saved connection IDs by trigger revision during activation. For System routes validate that saved connections belong to the designated system identity, including explicit alternatives. Git owns portable policy and slot names. Authorized deployment configuration owns account selection, with audited versioning. Plain workflow definitions remain reusable.

### Resolve per path without changing subject

System roots supply one explicit selection per required app and authenticated server. Compile a policy table keyed by trigger revision, full stable placement path, dependency kind and target including downstream apps. A workflow, agent, step or tool can independently inherit the immediate parent's effective map (default), reset a dependency to the trigger's root selection, or name another authorized system slot. Carry the entire map through intermediate nodes even when they make no service calls. Copy on descent and never mutate siblings. Require permission to assign each slot and check its tenant, environment, service, audience, resource, exact system owner and minimum scopes at configuration, admission and use. Narrow operation permissions after selection. A different account cannot widen them.

For example, the root chooses Calendar A and MCP M. An agent selects Calendar B while keeping M. Its step inherits B, its tool resets to A and the root's other branch still uses A. A separate server override must leave downstream choices intact. Revoking B blocks only B-dependent calls without substituting A. Persist the resolved table and digest atomically with admission, including provenance. Attempts and resumed children look up the pinned path even after edits.

### Select a shared service only for one User operation

User mode defaults to the initiating user's own authorized account for each personal dependency. An authorized developer with permission to assign a shared connection can propose a reviewed exception for one operation. Pin a portable slot in Git and resolve its separately approved environment mapping to one exact eligible `system_connections` record. A system grant alone is insufficient. Require approval of that specific shared use and verify scope, audience, resource constraints, binding version, current assignment authority and active grant. A shared binding never creates a second user or switches mode.

Key the rule by trigger revision, full placement path, dependency kind and target revision, operation and resource allowlist. Reject wildcard rules, duplicates, unapproved references, client-provided substitutions and nested user account selectors. Resolve the exact rule before checking grant availability. A missing or invalid shared binding blocks that operation. An absent rule always means personal. Never infer or retry a different source from an error. Server authentication, each downstream app, sibling and child operations require independent resolution. Shared access is never copied into an inherited map.

For example, the same user can check a personal Calendar and search company knowledge with a dedicated read-only service connection. Intersect current user entitlements and document access controls with the approved operation, resource allowlist, binding limits and live service grant. Reject unprovable permissions before dispatch and constrain results before disclosure, including cached results. Partition caches and receipts by authorized subject, resource scope and path. A service account's ability to read another team's documents cannot authorize the user.

Pin the policy and shared connection identity at admission. Resolve personal account references when first authorized. Recheck user, resource, assignment, connection and grant validity before each call, retry, resumed action or result disclosure. Record scoped audit events for assignment changes and decisions with the actor, immutable subject, mode, path, operation, safe connection reference, provenance, policy revision and outcome. Never include secrets, content or account identifiers in unrestricted views.

### Relational connection model

[Change 4](../2026-12-26-declare-skill-and-mcp-access/design.md#persist-registrations-and-requirement-edges) owns the registration tables. This change adds four distinct tables. The diagram shows the two alternative targets of each config. Exactly one target is mandatory.

```mermaid
erDiagram
    connected_apps ||--o{ mcp_server_app_requirements : required_app
    mcp_servers ||--o{ mcp_server_app_requirements : requires
    connected_apps |o--o{ user_connection_configs : app_target
    mcp_servers |o--o{ user_connection_configs : server_target
    connected_apps |o--o{ system_connection_configs : app_target
    mcp_servers |o--o{ system_connection_configs : server_target
    user_connection_configs ||--o{ user_connections : authorizes
    system_connection_configs ||--o| system_connections : provisions
```

Use the same non-null scope S (tenant, project, application, environment) on every row, key, index lookup and authorization decision. Config primary keys are (S, config_id). Enforce a complete app ID and revision or a complete server ID and revision using an explicit exclusive check rejecting partial pairs, both and neither. Composite foreign keys reference (S, app_id, app_revision) or (S, server_id, server_revision). Never accept a free-form target string or infer app authorization from a server relationship. Instance primary keys are (S, connection_id) with a non-null composite foreign key (S, config_id) into the matching ownership table. Scope account and principal lookups, enforce owner-kind consistency and reject cross-tenant joins. Restrict deletion of referenced rows and retain disabled identities for audit.

| Table | Meaning and constraints |
| --- | --- |
| `user_connection_configs` | Reusable setup for an app or server. Store target, revision, enabled state, method and validated non-secret parameters, issuer or audience where applicable, client and secret references and allowed scopes. |
| `user_connections` | Zero or many authorizations per config. Store the verified user principal, external account identity, opaque credential reference, granted scopes, authorized config revision, grant version, lifecycle state, expiry and revocation timestamps. Unique by (S, config_id, user_id, external_account_id) with canonical non-null account identity. One Salesforce OAuth setup can serve many users without sharing their authorizations. |
| `system_connection_configs` | Same setup fields for a designated system owner and one intended account. Distinct selectable accounts A and B use distinct configs. A config does not permit sharing in a User run. |
| `system_connections` | Same grant and lifecycle fields with the designated system principal and verified service account. Database UNIQUE (S, config_id) across all states. Zero before provisioning and exactly one row once provisioned. Derive provisioned status from the row and readiness from current validity. Revocation retains an unusable row. Reconnect or rotate in place using the expected grant version. Concurrent provisioning has one winner and conflicting attempts cannot silently replace the account. |

Keep secret material in protected secret storage. Resolve opaque references only in trusted adapters. No passwords, keys, tokens or assertions in config parameters, Git, logs, API projections or snapshots. Method selection is extensible and independent of subject and credential ownership. A delegated authorization-code flow with PKCE is a candidate for supported user-facing providers. Possible system adapters include client credentials, API key and JWT bearer. These are examples only. Unsupported methods remain unavailable. No new protocol or provider implementation is required here.

Version config edits and audit prior policy without secrets. A label edit cannot create a grant. Re-evaluate changes against the authorized revision, pinned target and current policy. A narrower policy immediately restricts access. Broader allowed scopes still require a corresponding grant and approval. Incompatible target, method, client, issuer or account changes disable reuse and require fresh authorization. Never retarget an active run. Same-account credential rotation preserves connection identity but invalidates old leases. Store durable references to the resolved policy revision and connection identity, never the credential itself.

### Pin authority atomically

Persist the immutable subject, authorized scope, manifest and per-operation policy pins with the root event deduplication record. Bind each personal service once after authorized choice. Carry a sealed root reference and placement path into every child and persisted wait. Verify parent consistency on dispatch and reload. External payload fields cannot set it. Retain initiating caller, operator, approver, worker and recipients separately for audit.

### Keep service authority at the adapter

Persist scoped connection metadata and protected secret references separately. Issue short leases tied to account identity, issuer, audience and grant generation. Recheck live revocation, minimum required scopes and current policy immediately before effects. Refresh tokens for the same authorized account only. Slack signing and delivery transport can authenticate ingress and deliver to sealed origins. They confer no Calendar or other project service authority. Separate these transport credentials from identity-bearing service calls.

## Risks / Trade-offs

- Legacy implicit identity → inventory and block ambiguous routes with explicit repair guidance.
- Selection changes during a long run → pin references, check revocation on every use and reject drift even after worker restart.

## Migration Plan

Extend the versioned migrations in `packages/storage/src/database.rs` after change 4. Use transactions, scoped constraints and enabled SQLite foreign keys on every connection. Upgrade populated SQLite and PostgreSQL fixtures twice, including interruption and concurrent bootstrap. Preserve existing run, state, catalog, Slack and Git records. The current in-memory `Connections` map has no durable grant history. Never fabricate rows from names, plaintext secrets or old run payloads. Support only verified, scoped imports with protected references or require reconnect. Keep compatible in-memory fixtures subject to the same constraints.

Migrate only provably verified caller routes to personal defaults. Require explicit review for every shared assignment. Keep uncertain history labeled and ambiguous routes blocked. On rollback retain tables and pins. Disable affected routes for workers unable to enforce scoped selections.
