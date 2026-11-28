# Proposal

## Why

The shared executor foundation supports multiple harnesses but has no application
root. Developers need one registry to assemble named executables and share their
recorded state between direct application usage, CLI and server adapters.

## What Changes

- Add the public SDK `Agent360Harness` root with registration, keyed lookup,
  deterministic listing, direct invocation and runtime-recorded invocation.
- Support default agents and independently authored executors; reuse borrowed
  providers/tools and one owned run store across registrations.
- Reject duplicate, empty or missing keys explicitly without replacing entries
  or dispatching unknown components.
- Wire the existing CLI demo and transport-neutral server facade to that root.
- Add a Cargo-runnable offline sales-agent app under apps/examples/sales-agent/ showing the
  public application root, typed qualification tool and an independent executor.
- Keep workflows, standalone tool registry, generalized service configuration,
  controllers, observability and HTTP networking as target architecture only.

## Capabilities

### New Capabilities

- `application-registry`: named executable composition and shared application
  access through library, CLI and transport-neutral API adapters.

### Modified Capabilities

None. The completed harness-neutral-core change and its acceptance scope remain
unchanged; this change composes that foundation.

## Impact

SDK gains a dependency on runtime; server gains SDK access. Core and runtime
remain independent of the application root and default-harness implementation.
No new shared packages or external dependencies are needed. The server facade
constructor now accepts an application rather than a raw run store. CLI syntax,
output and serialized run records remain unchanged. Work remains uncommitted.
