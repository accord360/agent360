# Named application registry

## Why

Compose named agents and independent executors over one shared runtime/store. Preserve exact keyed lookup, sorted component kinds, direct/tracked execution, failure semantics and shared API inspection. GTM agents is the credential-free runnable reference.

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

- `application-registry` — Compose named agents and independent executors over one shared runtime/store. Preserve exact keyed lookup, sorted component kinds, direct/tracked execution, failure semantics and shared API inspection. GTM agents is the credential-free runnable reference.

### Modified Capabilities

## Impact

Core remains neutral. Runtime depends on core. Application composes runtime and
owns registry/dispatch/policy enforcement. Adapters own bootstrap, incoming API/CLI
and outgoing integrations, depending only on lower packages. SDK exposes these
APIs and the macros crate. No package depends on apps. Real model providers,
token streaming, cancellation, production failover and GPUI remain deferred.
