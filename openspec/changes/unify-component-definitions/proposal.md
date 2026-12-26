# Proposal

## Why

Developers currently assemble similar behavior through several registries. An application needs one reliable answer to what is available, which configurations use it and which run actually invoked it.

## What Changes

- Introduce reusable, independently registered typed functions alongside agents, workflows, skills, Connected App definitions, MCP servers and named MCP operations. Let application authors create custom app integrations and definitions for their own or external MCP servers through the same public SDK interfaces as optional built-ins, without core edits.
- Separate an immutable definition, a configured use such as an agent tool or workflow step, and each execution with its own lineage. Keep the run subject, the owner of a connection used for one operation and the adapter's authentication method independently identifiable.
- Expose scoped discovery, exact lookup, authorized reverse usage and source provenance through the SDK and private management API.

## Capabilities

### New Capabilities

### Modified Capabilities

- `application-registry` — Extend the scoped registry with independently discoverable definitions and uses.

## Impact

First change. Extend project authoring, application discovery, catalog snapshots and admin projections. Keep current builders, macros, executable keys and deployment ownership. See the [series index and Mastra comparison](design.md#delivery-order-and-ownership).
