# Typed agent execution and permissions

## Why

A single SDK turn should enforce the same limits and permissions whether it streams, calls tools or completes synchronously.

## What Changes

- Expose versioned descriptors only for authorized keys.
- Derive identical schemas for equivalent builder and macro declarations.
- Bind grants to principal, action, resource and expiry and recheck each mutation and subscription emission.
- Resolve model-specific input, tool, streaming and structured output support against versioned adapter evidence.
- Enforce shared deadlines and call budgets across model and tool steps and return typed finish reasons and validated output.
- Serialize authorized sends by thread with explicit queue or reject behavior and scoped request keys.
- Check allowlists, batch identifiers, schemas and required argument-bound approvals before effects and validate outputs before reuse.
- Apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction.
- Deliver bounded text and structured deltas in order and validate complete tool batches before dispatch.

## Capabilities

### New Capabilities

- `agent-processors` — Ordered processor decisions.

### Modified Capabilities

- `application-registry` — Scoped discovery.
- `component-authoring` — Schema consistency.
- `run-control` — Revocable grants.
- `model-providers` — Operation negotiation, Native provider deltas.
- `agent-execution` — Bounded turn outcomes, Authorized tool receipts.
- `agent-sdk` — Concurrent session submission.

## Impact

Adapter evidence in map-rust-capability-coverage. Keep ordinary direct calls available.

Affected boundaries include `packages/sdk/src/host.rs`, `packages/sdk/src/authoring.rs`, `packages/application/src/identity.rs`, `packages/providers/src/lib.rs`, `packages/application/src/model_loop.rs`, `packages/core/src/model.rs`. See the roadmap on the separate `design/mastra-capability-coverage` branch for scope and order.
