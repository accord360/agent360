# Delegation and external integrations

## Context

Agent grants, durable receipts and worker recovery. Preserve bind-notification-webhook-to-sdk ownership of webhook registration.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [gateway](specs/model-routing/spec.md) | [Direct HTTP transport with bounded failure handling](../../../../packages/providers/src/transport.rs) | `ModelRouter::select(RequestCaps, Budget) -> Route` |
| [classify](specs/typed-classification/spec.md) | [Router policy can select a delegate](../../../../packages/application/src/dispatch.rs) | `Classifier::classify(Input) -> LabelSet` |
| [delegation](specs/agent-execution/spec.md) | [Bounded delegation and nested workflow invocation](../../../../packages/application/src/dispatch.rs) | `Supervisor::delegate(ScopedTask) -> ChildHandle` |
| [connection](specs/service-connections/spec.md) | [Application-level environment and identity settings](../../../../packages/adapters/src/bootstrap) | `Connections::lease(Principal, Service, Scopes) -> CredentialRef` |
| [protocol](specs/peer-interoperability/spec.md) | [Local McpServer inventory and invocation trait only](../../../../packages/application/src/config.rs) | `ProtocolPeer::discover(Scope) -> RemoteCatalog` |
| [channel](specs/outbound-delivery/spec.md) | [Web and Slack delivery with receipts](../../../../packages/adapters/src/outgoing/slack_web.rs) | `Channel::deliver(Origin, Message, IdempotencyKey) -> Receipt` |

## Goals / Non-Goals

A delegated task should retain caller limits and deliver a reply through the correct channel even when remote capabilities differ. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Resolve operation requirements, grant intersection and budget before choosing a peer. Keep credentials at the adapter boundary. Record each delivery against its origin and request identity.

Start with one synthetic channel reply and one local delegate. Add a mock MCP peer before testing ACP and A2A independently. A discovered operation enters the tool catalog only after schema and policy validation. Resolve credential references at the last transport boundary. Keep direct provider calls available if routing is disabled. Never downgrade a required grant on fallback.

First end-to-end fixture — when a verified user requests an authorized delegated action in a thread, the approved result returns once to that thread with a correlated receipt.

## Risks / Trade-offs

Transport timeout can conceal a completed request. Reconcile uncertain outcomes before any retry.
