# Core and harness authoring

Agent360 supports the first-party harness and independently authored harnesses.
The public foundation is `agent360-core` in `packages/core/`: model/message/tool
primitives, `ModelProvider`, `Tool`, `TypedTool`, `Executor`, run records and
`RunStore`. It has no dependency on SDK or default harness. This remains a
synchronous text-only foundation; it does not provide the full product roadmap.

## Default harness

`agent360-harness` owns `Agent` configuration and the bounded model/tool loop.
`Harness::new(&agent, &provider, &tools)` binds an agent to a provider and a slice
of tools. It implements the core `Executor` trait. `agent360-sdk` is a convenience
facade reexporting `Agent`, `Harness`, `execute`, typed tools and common core
traits; existing `agent360_sdk::{Agent, TypedTool}` authoring imports still work.

With those resources wired, call `harness.execute(input)` directly (import
`Executor`), or `runtime.run(id, &harness, input)` to record a local run.
The free `agent360_harness::execute(&agent, &provider, &tools, input)` function is
also available for direct use. The default loop still rejects duplicate/unknown
tools, validates tool inputs by deserializing before invocation and limits model
calls. A supplied schema is descriptive; it is not general JSON Schema validation.

See the [CLI composition](../apps/cli/src/main.rs) and run:

```sh
cargo run -p agent360-cli --locked -- demo "Hello, Agent360"
```

## Custom harness

Implement the core trait, binding your own policy, providers and tools in your
executor. No default `Agent` configuration or SDK dependency is required:

```rust
use agent360_core::{Executor, Result};
use agent360_runtime::Runtime;
use agent360_storage::MemoryRunStore;

struct Uppercase;
impl Executor for Uppercase {
    fn execute(&self, input: &str) -> Result<String> {
        Ok(input.to_uppercase())
    }
}

fn main() -> Result<()> {
    let custom = Uppercase;
    assert_eq!(custom.execute("hello")?, "HELLO");
    let runtime = Runtime::new(MemoryRunStore::default());
    let run = runtime.run("custom-1", &custom, "hello")?;
    assert_eq!(run.output.as_deref(), Some("HELLO"));
    Ok(())
}
```

For a model/tool example, see the independent
[OneToolHarness integration tests](../packages/runtime/tests/custom_harness.rs).
That custom policy requests one tool call through `ModelProvider`, invokes a
`TypedTool`, and uppercases the result without using the default loop. It uses the
same provider and memory-store adapters as the CLI. The test covers direct output,
runtime output, event sequences, persisted failures and duplicate-ID rejection
before re-execution. The runtime's normal and test dependency graphs exclude the
default harness and SDK.

```sh
cargo test -p agent360-runtime --locked --test custom_harness
cargo tree -p agent360-runtime --edges normal,dev
```

## Runtime behavior and migration

`Runtime::run(id, executor, input)` accepts `&dyn Executor`. It creates queued
(event 1), records running (event 2), invokes the selected executor, then records
succeeded/output or failed/error (event 3). An executor error becomes an
`Ok(RunRecord)` with failed status; storage errors propagate as `Err`. Panics are
not caught. Inspect the record's status rather than treating `Ok` as run success.
Direct execution does not record lifecycle state.

This unpublished source-breaking change replaces `agent360-contracts` and
`agent360_contracts` imports with `agent360-core` and `agent360_core`. `TypedTool`
moves to core; SDK reexports it. `Agent` moves to harness; SDK reexports it. Replace
old `runtime.run(id, &agent, &provider, &tools, input)` calls with
`runtime.run(id, &Harness::new(&agent, &provider, &tools), input)`.
Serialized run records and schema/API version constants are unchanged.

The memory store loses records on process exit. This describes the original
harness-neutral lifecycle slice. The separate graph engine now adds versioned
checkpoints, approvals, recovery and effect reconciliation without introducing a
runtime dependency on SDK/default harness. SQLite/PostgreSQL adapters are supplied
separately. See [APPLICATION.md](APPLICATION.md) for current graph APIs and limits.
The provider remains a deterministic fixture.

## Application-level registry

The SDK now exports **Agent360Harness**, a developer-built root for named default
agents and custom executors sharing one runtime/store. It supports registration,
listing, keyed lookup and direct or tracked invocation; CLI and transport-neutral
RunApi use the same root. See [APPLICATION.md](APPLICATION.md) for the exact API,
ownership, a working usage example and scope limits.

The later `agent-platform-foundation` change adds typed workflows, standalone
tools, scoped dispatch, memory and API/CLI startup. Production managed execution,
real providers and GPUI remain future work. Today's application root is distinct from
the low-level per-agent `Harness` and core `Executor` seam. Core and runtime remain
independently usable without SDK; the completed harness-neutral core acceptance
scope is unchanged by the separate `application-registry` implementation.
