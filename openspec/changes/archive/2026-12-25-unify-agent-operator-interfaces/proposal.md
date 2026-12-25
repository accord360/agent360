# Consistent SDK, CLI and Studio controls

## Why

Operators need the same authorized commands and intelligible failure states from every client.

## What Changes

- Negotiate API versions and expose typed errors, scoped pagination and idempotent mutation keys.
- Preserve run identity, cancellation, cursor gaps and authorization errors across Rust and TypeScript remote clients.
- Offer stable JSON and documented exit codes for discovery, run control and inspection.
- Render tool and approval events using declared surface capabilities and verify action context on submission.
- Let authorized editors discover eligible tools, inspect assignments and publish per-agent changes with generation checks.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `public-api` — Versioned command transport, Remote client consistency, Machine-readable command results.
- `message-content-rendering` — Interactive surface compatibility.
- `studio-configuration` — Agent tool assignments.

## Impact

Agent descriptors and execution-event-cursors. Keep compose-studio-and-retire-examples responsible for local startup.

Affected boundaries include `packages/adapters/src/incoming/api/http.rs`, `apps/studio-web/src/api/index.ts`, `packages/adapters/src/incoming/cli_groups.rs`, `packages/application/src/messaging.rs`, `packages/application/src/catalog.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
