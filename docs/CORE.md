# Core execution and application authoring

`agent360-core` defines messages, models, typed tools, `Executor`, run records and
storage contracts. It depends on neither application, runtime, SDK nor adapters.
Implement `Executor` to supply independent execution behavior.

The application package supplies `Agent` and `AgentLoop`, the bounded model/tool
executor. The SDK reexports these types, typed tools and execution helpers.

```rust,ignore
use agent360_sdk::{Agent, AgentLoop, Executor};
let agent = Agent::new("demo", "Echo the request", "fixture/echo");
let executor = AgentLoop::new(&agent, &provider, &tools);
let output = executor.execute("hello")?;
let recorded = runtime.run("run-1", &executor, "hello")?;
```

Direct execution does not create lifecycle state. `Runtime::run` accepts any
core executor and records queued/running/succeeded or failed events. Executor
errors produce a failed run record; storage failures propagate as errors. Duplicate
run IDs fail before executing again. The default loop validates typed tool input,
rejects unknown/duplicate tools and enforces its model-call budget.

`Application` is the named component registry and dispatch facade.
`ApplicationConfig` is its bulk configuration. `AgentLoop` is a per-agent
executor, not the application or a deployment layer. Policy belongs on each Agent
(and on annotated AgentOptions), with safe defaults. Shared dispatch validates
and enforces that policy without a separate policy registry.

Adapter-owned `bootstrap`, exposed by SDK, handles process startup: settings, storage selection/injection,
trusted identity, application construction and CLI/API mode selection. Adapters
own concrete incoming API/CLI and outgoing integrations. There is no standalone
bootstrap package. Applications normally use:

```rust,ignore
agent360_sdk::Application::launch(application::definition()?)
```

The [GTM agents example](../apps/examples/gtm-agents/src/application.rs) shows a
central declaration with modular function handlers. [AUTHORING.md](AUTHORING.md)
documents attributes and explicit execution choices.

The independent [executor tests](../packages/runtime/tests/custom_executor.rs)
exercise direct/tracked success, failure, duplicate-ID rejection and core-only
composition. Runtime's dependency graph excludes application, SDK and adapters:

```sh
cargo test -p agent360-runtime --locked --test custom_executor
cargo tree -p agent360-runtime --edges normal,dev
cargo run -p agent360-echo-agent --bin agent360 --locked -- demo "Hello, Agent360"
```

Versioned workflow execution adds checkpoints, explicit routing/parallel joins,
approvals and effect reconciliation. See [APPLICATION.md](APPLICATION.md) for
contracts and limits. In-memory storage is ephemeral. SQL stores and local recovery
tests do not establish production failover or arbitrary exactly-once external effects.
