# Design

## Context

See proposal.md for motivation. Before this change, runtime imported Agent from
SDK and called the default harness directly; TypedTool lived in SDK, and adapters
depended on the public contracts package. The implemented slice moves these
boundaries as described below. Execution remains synchronous and text-only, and
storage remains in memory. The later application-registry section is target
architecture, outside this change's completed implementation and acceptance tasks.

## Goals / Non-Goals

Goals: maintain six shared packages, support both harness choices with one runtime
method, preserve serialized run records and tool validation, and prove dependency
independence in a runtime integration test.

Non-goals: async traits, streaming, leases, replay, cancellation, effects policy,
new provider implementations, generalized workflow state or feature parity.

## Decisions

- Rename packages/contracts to packages/core, keeping existing public primitives.
  Move TypedTool and its tests into core. A new seventh package or compatibility
  shim would fragment the unpublished foundation without a migration need.
- Define an object-safe synchronous Executor trait in core with
  `execute(&self, input: &str) -> Result<String>`. Providers, tools and configuration
  are supplied when constructing a harness, not as default-specific runtime
  parameters. A generic execution context is premature for the current text loop.
- Move Agent into the harness and add a borrowing Harness adapter implementing
  Executor. Keep the existing direct execute function; SDK reexports the default
  authoring types and core helpers. The harness no longer depends on SDK.
- Runtime accepts `&dyn Executor` with run ID and input. It depends only on core;
  existing success/error and storage-failure behavior remains. It does not catch
  panics or guarantee recovery from external effects.
- An independently authored one-tool harness lives in a runtime integration test,
  uses core plus existing fixture/storage adapters, and runs directly and through
  runtime. Runtime's complete dependency graph excludes SDK and default harness.

## Risks / Trade-offs

- Unpublished source-breaking crate/signature changes → migrate all workspace
  consumers together and document the old/new imports and call shape.
- The small synchronous trait cannot express future streaming or checkpoints →
  explicitly keep those deferred rather than promising ABI/API stability.
- Sequence checks provide in-process storage consistency, not durability → preserve
  current disclaimers and avoid calling this a production durable core.

## Migration Plan

Rename the contracts package and imports, move typed tools and Agent to their
owners, rewire dependencies with Cargo tooling, migrate runtime/CLI/tests, and run
locked checks. Existing serialized records retain their shape and schema version.
No deployed database migration is needed. This work stays uncommitted for review.

## Implemented package dependencies and runtime composition

Solid arrows mean Rust package dependencies. Dashed arrows mean injected calls
through core traits, not dependencies on those concrete packages. Custom harness
is application/test code, not a seventh shared package. Runtime's adapter
dependencies exist only in its integration tests.

```mermaid
flowchart TD
    SDK["SDK convenience facade"] --> Core["agent360-core: primitives, TypedTool, Executor, RunStore"]
    SDK --> Default["Default harness: Agent and bounded loop"]
    Default --> Core
    Custom["Custom harness: application or test code"] --> Core
    Runtime["Runtime: local run lifecycle"] --> Core
    Provider["Provider adapters"] --> Core
    Storage["Storage adapters"] --> Core
    Runtime -. "execute via injected Executor" .-> Default
    Runtime -. "execute via injected Executor" .-> Custom
    Runtime -. "persist via injected RunStore" .-> Storage
    Default -. "complete via ModelProvider" .-> Provider
    Custom -. "complete via ModelProvider" .-> Provider
```

## Implemented direct execution and runtime recording

Direct execution calls the selected executor without recording a run. Both
harnesses use the same hosted path below. Store failures propagate as errors;
if create rejects a duplicate ID, the executor is never invoked. This diagram
shows successful storage operations, not restart recovery or panic handling.

```mermaid
sequenceDiagram
    participant App as Application
    participant Runtime
    participant Store as RunStore
    participant Exec as Selected Executor
    opt Direct invocation without lifecycle recording
        App->>Exec: execute(input)
        Exec-->>App: Result of text or error
    end
    App->>Runtime: run(id, executor, input)
    Runtime->>Store: create queued snapshot and event 1
    Store-->>Runtime: created
    Runtime->>Store: save running snapshot and event 2 (expect 1)
    Store-->>Runtime: saved
    Runtime->>Exec: execute(input)
    alt Execution succeeds
        Exec-->>Runtime: Ok(output)
        Runtime->>Store: save succeeded snapshot and event 3 (expect 2)
    else Execution fails
        Exec-->>Runtime: Err(error)
        Runtime->>Store: save failed snapshot and event 3 (expect 2)
    end
    Store-->>Runtime: saved
    Runtime-->>App: Ok(run record with output or error)
```

## Proposed application registry: Agent360Harness

Follow-up status: the separate [application-registry change](../application-registry/design.md)
now implements named default agents/custom executors and shared local runs in the
SDK root. The broad diagram and config sketch below remain a target beyond the
core slice; they are not the current API reference. See
[implemented application usage](../../../docs/APPLICATION.md) for today's API.
The completed core specs and tasks remain unchanged.

The confirmed application-level direction is one developer-built root, analogous
in role to a `new Mastra(config)` application registry. The proposed public name
is **Agent360Harness**. It represents the whole application, not a configured
single-agent model/tool loop. That root name is now exported by the SDK in the
follow-up change, while the generalized constructor/configuration and invocation
signatures below remain proposed. The follow-up does not add acceptance tasks to
this completed core slice.

### Responsibilities and boundaries

- Register named agents, workflows and tools, plus optional custom executors or
  controllers. Components are discoverable and invocable by their registered keys.
  The facade offers typed lookup surfaces; a custom executor need not pretend to
  be a default agent. Exact key namespaces and lookup error types remain to be
  designed before implementation.
- Configure shared application services: provider registrations, storage and,
  as support is built, observability, connection resolution and policy services.
  Registration does not imply those services or their production guarantees are
  already implemented. Credentials remain out of model-visible messages.
- Compose the chosen executors with the runtime when run lifecycle recording is
  requested. The registry resolves named definitions and services; individual
  harnesses/controllers own execution policy, while runtime owns run records and
  lifecycle. Future workflow execution needs its own implementation and contracts;
  it is not made functional simply by registering a workflow name.
- Pass the same built root to CLI and HTTP adapters. Each exposes the registered
  application rather than rebuilding its own inventory or policy. HTTP listening,
  routing, transport middleware/authentication configuration and CLI parsing stay
  with their adapters by default. Identity and authorization context can cross
  the application boundary through explicit contracts as those are designed.
- Keep core independently usable for custom harness authors. This facade can be
  offered through the SDK without making core or runtime depend on it. The
  current per-agent `Harness` remains the low-level default-loop adapter, and
  `Executor` remains the current synchronous input-to-output interface. Future
  controller APIs are not aliases for capabilities this seam cannot express.

### Proposed composition diagram

Every arrow below describes application composition, lookup or invocation, **not**
a Rust package dependency. The broad registry surface, named workflows/controllers,
shared observability and HTTP hosting remain targets beyond the core slice. Existing core, default/custom
executor and runtime seams provide only the synchronous in-memory foundation.

```mermaid
flowchart TD
    Dev["Developer application configuration"] --> Root["Proposed Agent360Harness application registry"]
    CLI["CLI adapter and CLI settings"] -->|same built application| Root
    HTTP["HTTP adapter and transport settings"] -->|same built application| Root
    Root -->|register and look up by key| Agents["Named agents"]
    Root -->|register and look up by key| Workflows["Named workflows - future execution support"]
    Root -->|register and look up by key| Tools["Named tools"]
    Root -->|optional registrations| Custom["Named custom executors or future controllers"]
    Root -->|configure and resolve| Services["Shared providers, storage, future observability and policy"]
    Root -->|recorded invocation of resolved executor| Runtime["Runtime lifecycle through core interfaces"]
    Runtime -->|invoke selected Executor| Execution["Default per-agent Harness or independent executor"]
    Agents -->|bind definition and resources| Execution
    Custom -->|bind supported executor| Execution
    Execution -->|invoke registered tools| Tools
    Execution -->|resolve supported resources| Services
    Runtime -->|persist via RunStore| Services
    Core["Independent agent360-core APIs"] -.->|foundation for custom authoring| Custom
```

Workflow and controller registrations are shown as future composition points,
not as existing runtime paths. No runtime dependency on the proposed root or on
the concrete default harness is introduced by this target design.

### Proposed Rust usage sketch

This is illustrative Rust-shaped API design, not compiling usage for the current
workspace. The values such as `assistant`, `triage`, `echo` and `custom_executor`
represent developer-authored definitions. Constructor validation, ownership,
async behavior and component-specific input/output types are deliberately not
settled by this sketch.

```rust,ignore
// TARGET API: these generalized config/lookup/adapter methods do not exist yet.
let app = Agent360Harness::new(
    Agent360Config::default()
        .agent("assistant", assistant)
        .workflow("triage", triage)
        .tool("echo", echo)
        .executor("custom", custom_executor)
        .services(shared_services), // providers/storage; more services over time
)?;

// Lookup and invocation are by registered key, not a single root agent config.
let agent = app.agent("assistant")?;
let result = agent.invoke(agent_input)?;
let workflow = app.workflow("triage")?;
let outcome = workflow.invoke(workflow_input)?;
let tool = app.tool("echo")?;
let tool_result = tool.invoke(tool_arguments)?;
let executor = app.executor("custom")?;
let custom_output = executor.execute(custom_input)?; // direct core seam

// Separate entry points can expose the same app definition and shared services.
cli_adapter.run(&app, cli_options)?;
http_adapter.serve(&app, http_options)?; // bind address/auth/routing live here
```

The adapter lines illustrate separate hosting entry points; they do not imply
that a blocking CLI loop and HTTP server run sequentially in one production host.
Controller registration is optional future extension surface, not an implemented
method. Direct component execution and runtime-recorded invocation will need
explicit entry points so persistence guarantees are never inferred from lookup.

### Current implementation versus target

| Concern | Core slice alone (before application follow-up) | Confirmed direction / proposed follow-up |
| --- | --- | --- |
| Public foundation | `agent360-core` traits and typed tools | Keep usable independently of facade and default harness |
| Default agent execution | `Agent` plus per-agent `Harness` with a bounded loop | Register multiple named agent definitions in one application |
| Custom harness | Core `Executor`, verified directly and through runtime | Optional named executors/controllers in the root |
| Application root | No registry or `Agent360Harness` symbol | One application registry with shared services and keyed lookup/invocation |
| Workflows | No workflow execution implementation | Named definitions and workflow execution contracts built separately |
| Runtime | Synchronous lifecycle records in an in-memory store | Compose behind named execution while retaining lifecycle ownership |
| Adapters | CLI wires one demo; server is a read-only API library | CLI/HTTP expose the same registered application with adapter-owned transport settings |
| Shared services | Fixture provider and memory store wired explicitly | Root-level configuration as provider/storage/observability support grows |

The implemented dependency and execution diagrams above describe the core slice
before the separate application-registry follow-up. This target section records the user's architectural direction;
it does not claim the facade, lookup APIs, workflows, hosting, observability,
async execution or durability have shipped.
