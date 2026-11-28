# Design

## Context

The completed harness-neutral-core slice supplies Executor, default Agent/Harness
and a runtime accepting any executor. Its application-registry target is captured
in the earlier design. This change implements only named agent/executor composition
and shared local run state; see proposal.md for motivation and scope.

## Goals / Non-Goals

Goals: one public root, stable registry introspection, explicit direct/tracked
paths and adapters observing the same application. Keep six reusable packages.

Non-goals: workflows, standalone tool/service registries, controllers, async or
concurrent hosting, observability, authentication and HTTP networking. Provider
and tool resources are reused by reference, not resolved through a new container.

## Decisions

- Put Agent360Harness in SDK. It owns a Runtime<S> and a BTreeMap of named boxed
  core executors with a resource lifetime. No new package or root dependency in
  core/runtime is needed. The name identifies the application, distinct from the
  default per-agent Harness. Runtime retains lifecycle and persistence ownership.
- Use new(store) plus fallible mutable register_agent/register_executor methods.
  Agents own their Agent config and borrow provider/tool instances. Custom
  executors are moved into the registry and can borrow resources. This avoids
  static-only resource requirements or speculative Send/Sync/async constraints.
- Keys are exact strings in one namespace, distinct from Agent.name. Reject
  empty/whitespace-only keys and duplicates; do not replace existing components.
  BTreeMap produces deterministic listing with Agent/Executor kinds. get returns
  a borrowed core Executor; invoke is direct and run is explicitly tracked.
- Run IDs remain unique across the whole application's store. Missing component
  lookup happens before runtime creation. Existing run records retain their shape;
  the component key is not yet persisted as run metadata. get_run reads the same
  store regardless of which component produced a record.
- The transport-neutral RunApi borrows the SDK root and delegates components,
  run and get_run. CLI constructs one root, registers demo, invokes by key and
  reads the snapshot through RunApi. No server listener or transport settings are
  added to the root. SDK does not depend on server.

```mermaid
flowchart TD
    CLI["CLI composition"] --> App["SDK Agent360Harness"]
    Server["Transport-neutral RunApi"] --> App
    App --> Registry["Named Agent or Executor entries"]
    Registry --> Agent["Owned Agent config with borrowed provider/tools"]
    Registry --> Custom["Independent core Executor"]
    App --> Runtime["Runtime with one shared store"]
    Runtime --> Core["core Executor and RunStore interfaces"]
    Agent --> Core
    Custom --> Core
```

The runnable `apps/examples/sales-agent/` app also composes this public root, with a
scripted sales provider, typed qualification tool and a custom sales-note executor.
It demonstrates both direct and recorded invocation without transport hosting.

Arrows show composition/use, not every Rust package dependency. SDK depends on
core, harness and runtime; server on SDK/core; runtime and harness on core only.

## Risks / Trade-offs

- Borrowed resources must outlive the application → express this in its lifetime
  and document ownership; avoid claiming a background or concurrent host.
- Synchronous executors may return errors or panic → retain runtime behavior:
  execution errors become failed records, storage errors propagate, panics are
  not caught and this slice offers no recovery.
- Original records lack component provenance → disclose this limit; add a
  versioned metadata contract in a later scoped change.
- Server constructor changes from store to application → migrate workspace callers
  and test application/facade state sharing and existing CLI output.

## Migration Plan

Add the SDK root without changing low-level core/harness/runtime APIs. Migrate CLI
and RunApi composition, add registry/adapter tests, document implemented APIs and
remaining target architecture, then run locked checks and OpenSpec validation.
No records or schemas are migrated; no commit is made in this task.
