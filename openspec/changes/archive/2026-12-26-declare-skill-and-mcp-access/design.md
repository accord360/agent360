# Design

## Context

`packages/adapters/src/isolation/mod.rs` checks skill grants and resource access. `packages/core/src/platform.rs` supplies a narrow MCP operation interface. Existing references describe relationships but cannot explain every service a trigger might use. Build on the registry and binding changes. Include SDK presets in contract tests.

## Goals / Non-Goals

**Goals** — Make assignments explicit and explain required, conditional and effective access for an entire application before enabling a trigger.

**Non-goals** — No arbitrary plugin installation, dynamic tool discovery at execution, implicit connections or full MCP transport suite.

## Decisions

### Register and pin operations

Expose `skill(ref)` and `mcp_tool(server, operation)` on agents and workflows. Pin skill digest, allowed resources and tools, approved server origin, audience and operation schemas. Only trusted adapters negotiate tool access. Skill text, model output and server advertisements cannot install capabilities. Keep MCP transport authorization distinct from each underlying service's separately authorized grant, following [MCP authorization](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization). Reject token forwarding.

### Keep Connected Apps separate from MCP servers

Provide open-ended app descriptors such as Google Calendar, Sheets, Drive, Salesforce, Seismic and Gong. A custom app declares its service key, resources, supported scopes and approved resolver. A server declares its own auth requirement (including explicitly public where allowed), plus zero or more app needs. A selected operation adds its own needs. A direct app binding shares that app’s definition without implying use of the server. Require separate scoped authorization at each trusted boundary. Block operations that require delegated access the adapter cannot enforce.

### Persist registrations and requirement edges

Materialize SDK declarations from reviewed releases into three relational tables. Use scope S = tenant, project, application and environment. Keys below include every S column. Preserve stable IDs and immutable revisions. Keep earlier revisions for pinned runs. Registration carries no account, token or grant.

| Table | Key and contents |
| --- | --- |
| `connected_apps` | Primary key (S, app_id, app_revision). Store the service key, display metadata, allowed operations, resource and scope descriptors, release provenance and adapter reference. |
| `mcp_servers` | Primary key (S, server_id, server_revision). Store approved endpoint reference, audience, authentication requirement, operation catalog and schema digests, and release provenance. |
| `mcp_server_app_requirements` | Composite foreign keys to the scoped server revision and scoped app revision. Unique per pair, selector and resource constraint. Record minimum scopes, action and reason. Use a non-null selector for all operations or a validated named tool at that server revision. |

One server can require many apps and one app can serve many servers. The selected tool adds its own requirements to server-wide needs and can narrow eligible resources. It cannot discard a mandatory server need or import a sibling tool's access. Validate selectors against pinned operations before inserting edges. Reject dangling, duplicate and cross-scope edges. Restrict removal while referenced. Publish the versioned graph in one transaction, leaving the prior graph intact on failure. Configuration references these scoped keys in [change 5](../2026-12-26-pin-trigger-execution-identity/design.md#relational-connection-model). Keep credentials and connection selection outside this graph. Run the Company Search fixture through these same tables with both developer-operated and external endpoint declarations. A custom app needs no core-specific registration code.

### Compile requirements from reachable edges

Represent each need by service, audience, resource constraint, action and minimum scopes. Traverse the versioned graph from each trigger with deterministic ordering. Include tool options, nested workflows, bounded dynamic sets and conditional edges. Compute a fixed point on permitted cycles and retain predecessor edges for explanation. Index each requirement occurrence by trigger, placement path, dependency kind, target, operation and resource. Group equivalent needs for display only. Preserve each path’s minimum scopes, reason, introducing server or tool and connection choice. Reject incompatible audiences within a selection. Independent system placements can resolve distinct authorized accounts for the same app. Bound expansion and fail validation on overflow instead of dropping a requirement. In User mode classify each occurrence as personal unless the reviewed trigger policy explicitly designates one shared service slot for that exact operation, dependency and allowed resource set. Reject wildcard designations. Distinguish who executes, who owns the account and how its adapter authenticates.

### Limit authority at execution

Store a manifest digest with the release and render the authorized graph with paged reasons. Diff before review. Require explicit coverage for System in change 5. In User mode, prompt only for missing personal grants in change 6. A shared requirement needs its own valid assignment. Resolve server authentication and each downstream app separately before sending data. Deny if caller rights, resource filters, operation limits or service grants cannot all be enforced. Never derive authorization from a global union of scopes.

## Risks / Trade-offs

- Sensitive dependency names could leak → apply visibility before traversal results leave the server.
- Mutable MCP inventory → verify pinned versions and require review on drift. Never widen permissions while retrying.

## Migration Plan

Adapt known existing declarations and report unresolved edges in a preview. Block new unresolved protected paths. Keep old manifests readable and allow rollback by reverting the active release without upgrading grants. Add versioned SQLite and PostgreSQL migrations alongside existing storage migrations. Rebuild registrations only from verified release metadata. Test reruns, interrupted imports, missing provenance and rollback without modifying unrelated state.
