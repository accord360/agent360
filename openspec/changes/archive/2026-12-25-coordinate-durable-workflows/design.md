# Recoverable workflows and workers

## Context

Agent contracts and the checkpoint format in map-rust-capability-coverage. Supply the storage and lease primitives before testing crash recovery. Leave workflow built-ins to add-workflow-control-builtins.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [store](specs/execution-recovery/spec.md) | [SQL persistence and versioned component state](../../../../packages/storage/src/database.rs) | `Store::capabilities() -> StoreCaps` |
| [workflow](specs/workflow-graphs/spec.md) | [Graph contracts, branches, loops, joins and approvals](../../../../packages/runtime/src/graph.rs) | `WorkflowBuilder::compile() -> VersionedPlan` |
| [worker](specs/worker-ownership/spec.md) | [Local enqueue and durable workflow records](../../../../packages/application/src/dispatch.rs) | `WorkQueue::claim(WorkerId, Ttl) -> Lease` |
| [bus](specs/journal-subscriptions/spec.md) | [Durable event history and progress hooks](../../../../packages/core/src/platform.rs) | `EventBus::subscribe(Topic, After) -> Subscription` |
| [fork](specs/execution-recovery/spec.md) | [Attempt history and explicit retries](../../../../packages/runtime/src/graph.rs) | `RunAdmin::fork(CheckpointRef, EffectPolicy) -> RunId` |
| [schedule](specs/event-dispatch/spec.md) | [Cron ticks, webhooks and targeted dispatch](../../../../packages/application/src/dispatch.rs) | `ScheduleStore::due(Clock, Cursor) -> Batch` |
| [signal](specs/conversation-notifications/spec.md) | [Durable notifications and conversation mapping](../../../../packages/application/src/notifications.rs) | `Inbox::push(Subject, SignalId, Payload) -> Ack` |

## Goals / Non-Goals

A restarted host must continue scheduled work without duplicating an effect or accepting a stale worker write. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Use SQL revisions for ownership, journal transitions and an outbox in one transaction. Treat notifications as hints. Run the same recovery suite with a controlled clock and competing claimants.

Stage versioned journal readers before enabling claims. Claim and compare the owner fence in the same database as the run. Persist schedule occurrence, inbox and outbox keys with their scope. A replacement owner resumes from the last committed receipt through the existing durable-turn contract. Roll back by stopping new claims and draining compatible workers. Older graph records remain graph-only.

First end-to-end fixture — when an owner disappears after a tool receipt commits and its claim expires, a replacement continues from the committed revision and reuses the receipt.

## Risks / Trade-offs

Lease expiry can overlap external work. Keep uncertain outcomes pending reconciliation and reject stale commits.
