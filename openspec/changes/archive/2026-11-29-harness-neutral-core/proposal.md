# Neutral core and independent execution

## Why

Expose neutral model/message/tool/Executor/RunStore contracts. Keep runtime independent of application, SDK and adapters while preserving the default bounded AgentLoop and exact demo lifecycle/output behavior.

## What Changes

The final accepted public vocabulary is Application, ApplicationConfig and
AgentLoop. Agent-owned policy sits beside instructions/model/provider/tools;
central host bootstrap enables Web/Slack and wires transports once. Explicit
triggered_workflows select workflow targets and translate payloads. SDK exposes
adapters without owning their implementation. All authoring macro implementations
live in macros, with runtime support in application/core/runtime as appropriate.

The historical change ID is retained for traceability. Earlier Sales/singular-GTM
names, separate policy maps, a separate bootstrap package and folder-owned
configuration collections are superseded by explicit user decisions. Current
compatible state must reopen. Historical naming/graph migrations are documented
without claiming automatic compatibility or removing stored data.

## Capabilities

### New Capabilities

- `agent-execution` — Expose neutral model/message/tool/Executor/RunStore contracts. Keep runtime independent of application, SDK and adapters while preserving the default bounded AgentLoop and exact demo lifecycle/output behavior.

### Modified Capabilities

## Impact

Core remains neutral. Runtime depends on core. Application composes runtime and
owns registry/dispatch/policy enforcement. Adapters own bootstrap, incoming API/CLI
and outgoing integrations, depending only on lower packages. SDK exposes these
APIs and the macros crate. No package depends on apps. Real model providers,
token streaming, cancellation, production failover and GPUI remain deferred.
