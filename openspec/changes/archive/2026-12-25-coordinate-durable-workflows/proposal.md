# Recoverable workflows and workers

## Why

A restarted host must continue scheduled work without duplicating an effect or accepting a stale worker write.

## What Changes

- Atomically commit journal entries, checkpoint revisions and outgoing intents on capable stores.
- Bind input schemas, branches, joins and nested steps to the admitted plan revision.
- Issue expiring claims with increasing fences and check ownership at every durable transition.
- Persist acknowledged offsets per authorized subscriber and catch up from journal sequence after lost notifications.
- Create a distinct run from an authorized compatible checkpoint with parent lineage and external effects disabled by default.
- Persist timezone, missed-tick policy and stable occurrence identity across worker restarts.
- Bind each signal to an authorized target and deduplicate by source, target and signal identity.

## Capabilities

### New Capabilities

- `worker-ownership` — Fenced worker claims.
- `journal-subscriptions` — Recoverable subscriptions.

### Modified Capabilities

- `execution-recovery` — Transactional state revisions, Independent execution branches.
- `workflow-graphs` — Pinned workflow plans.
- `event-dispatch` — Durable schedule occurrences.
- `conversation-notifications` — Scoped durable signals.

## Impact

Agent contracts and the checkpoint format in map-rust-capability-coverage. Supply the storage and lease primitives before testing crash recovery. Leave workflow built-ins to add-workflow-control-builtins.

Affected boundaries include `packages/storage/src/database.rs`, `packages/runtime/src/graph.rs`, `packages/application/src/dispatch.rs`, `packages/core/src/platform.rs`, `packages/application/src/notifications.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
