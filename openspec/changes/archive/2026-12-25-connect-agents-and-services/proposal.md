# Delegation and external integrations

## Why

A delegated task should retain caller limits and deliver a reply through the correct channel even when remote capabilities differ.

## What Changes

- Resolve aliases using required capabilities, policy and remaining budget before transport.
- Validate labels against the declared set and return explicit abstention when confidence is insufficient.
- Intersect child authority and remaining budget with the parent and propagate cancellation through the delegation chain.
- Resolve renewable service grants through opaque handles and check revocation at use.
- Discover and authorize MCP tools, ACP sessions and A2A tasks under separately tested protocol versions.
- Validate ingress authenticity and bind reply receipts to connection, thread and delivery key across retries.

## Capabilities

### New Capabilities

- `model-routing` — Eligible fallback routes.
- `typed-classification` — Constrained classification.
- `service-connections` — Scoped credential leases.
- `peer-interoperability` — Independent protocol negotiation.

### Modified Capabilities

- `agent-execution` — Bounded handoffs.
- `outbound-delivery` — Origin-bound channel adapters.

## Impact

Agent grants, durable receipts and worker recovery. Preserve bind-notification-webhook-to-sdk ownership of webhook registration.

Affected boundaries include `packages/providers/src/transport.rs`, `packages/application/src/dispatch.rs`, `packages/adapters/src/bootstrap`, `packages/application/src/config.rs`, `packages/adapters/src/outgoing/slack_web.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
