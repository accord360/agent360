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

## Common model contracts and source migration

All model providers implement the core synchronous `ModelProvider` trait.
[Provider usage and coverage](PROVIDERS.md) documents OpenAI, Anthropic, Gemini,
Echo, shared options, inference controls, safe configuration and offline evidence.

The initial model contract has changed before stable compatibility guarantees:

- `complete` returns `ModelResult<ModelResponse>` with typed safe `ProviderError`;
  executor/application code converts it to the existing core Error with `?`.
- Replace `Message { role, content: String, tool_name }` with `Message::text` or
  ordered ContentBlock values. Use `text_content()` for fixture text extraction.
- Replace exclusive `ModelResponse::Text`/`ToolCall` variants with
  `ModelResponse::text(model, text)` / `tool_call(model, id, name, arguments)` or a
  response envelope. `final_text()` rejects pending calls and unsuccessful finishes.
- `ModelRequest` gains typed `options`; `ModelRequest::new(model, messages)` supplies
  defaults. `Agent::with_model_options` and function `AgentOptions.model_options`
  configure the same properties, including reasoning effort and thinking.
- Implement side-effect-free `Tool::validate_input(&Value)` in custom tools.
  TypedTool supplies Serde validation. The loop prevalidates a whole batch before
  effects; dynamic failures still stop the batch without rolling back earlier calls.
- `descriptor()` and `reasoning_capabilities(model)` have conservative defaults for
  custom providers; override them when publishing additional support.

Direct workflow model tasks now serialize the normalized envelope (`model`,
`content`, `finish_reason`, `usage`, `response_id`, `continuation`), rather than the
old tagged single-response enum. Consumers must migrate that output shape; routers
consume successful final text only. Existing application conversation records and
lifecycle snapshots keep their string/storage shapes. They are not automatically
converted into resumable native provider transcripts. Do not resume in-flight
provider turns across incompatible binaries. No stable migration guarantee is implied.

## Agent lifecycle progress

Core `AgentProgress`/`AgentPhase` and `ProgressSink` describe application status,
not model thinking text. An optional `Invocation.progress` observer receives
ordered start/model/tool/preparing-response/completion/failure phases. Events carry
only the agent and registered tool name; prompts, arguments, results, raw errors
and opaque provider continuation are excluded. The observer is not serialized.

`AgentLoop`, owned agents and function `AgentContext::complete` propagate the
observer. `execute_report_with_context` supports direct SDK use, and
`Application::dispatch_with_progress` attaches an observer to a scoped chat.
Already-enqueued workflows restore the current observer after loading stored
context. Custom executors can emit the same events. Observers must not panic;
built-in transport failures do not change execution results or retry tools.

Progress completion means the model loop produced final text. The transport's
final result remains authoritative, including later handler/serialization failure.
Existing trace-only execution helpers retain their behavior without an observer.

Surface rendering stays in adapters: Slack uses native thinking labels and separate
final replies, CLI uses stderr activity and stdout results, and live web SSE
includes explicit activity state. No frontend or private reasoning display is
implied by the common progress contract.

## Execution control

Invocation carries optional live ExecutionControl plus persisted absolute deadline
and harness-assigned control root. ModelRequest carries the same live control,
skipped by serialization. StopReason distinguishes cancellation and deadline
expiry. Context-aware custom executors/tasks/tools can poll check_control();
Tool::invoke_with_context preserves the original invoke method for existing tools.
See [run control](RUN_CONTROL.md) for propagation, durability and preemption limits.
