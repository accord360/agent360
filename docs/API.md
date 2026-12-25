# Agent360 public API

Run `cargo run --locked -p agent360-sdk --example quickstart` from the repository root.
The [complete source](../packages/sdk/examples/quickstart.rs) uses Tokio and one SDK import.
Use [named tools](AUTHORING.md), [model bindings](PROVIDERS.md) and
[application hosting](APPLICATION.md) to extend it.

## Choosing an entry point

| Goal | Recommended | Retained advanced path |
| --- | --- | --- |
| One reply | AgentBuilder with Model, then prompt().await | Agent, Application::register_agent and invoke |
| Recorded execution | Host::application().run with a run ID | Application::run |
| Tool | #[tool(args)] and .tool(function::register()) | #[tool] request struct or Tool implementation |
| Conversation | .short_term_memory(n), then .chat()? and .prompt(text).await | dispatch with a verified caller |
| Persistent chat | ApplicationBuilder with storage, then Host::chat | ApplicationConfig with separate state stores |
| Workflow | WorkflowBuilder with typed contract and steps | Graph and explicit Node transitions |
| Run control | Host::run_handle(id, caller) | Application inspection and control methods |
| Custom execution | BuiltAgent::into_options or registration | #[agent], AgentRegistration, custom executor |
| Deployment | Application::launch with an application definition | Explicit HTTP router and CLI adapter |

## Bounded turns

Run `cargo run --locked -p agent360-sdk --example turns` for an
[offline comparison](../packages/sdk/examples/turns.rs) with `prompt` and `chat`.

```rust
let limits = TurnLimits { max_calls: Some(2), ..Default::default() };
let outcome = agent.turn(TurnInput::new("hello"), limits).await?;
if outcome.finish_reason == TurnFinishReason::BudgetExhausted {
    // Inspect outcome.model_calls and outcome.tools.len() before deciding what to do.
}
```

Use `BuiltAgent::turn` on Tokio or `AgentLoop::turn` synchronously. The SDK
returns an outer error for scheduling or an incompatible strategy. The outcome
carries a text result or execution error, the last returned model finish reason
(if any), logical provider attempts and attempted tool exchanges. Treat those
exchanges as private. `prompt` returns just the result. Routing and workflow
strategies require a host.

- Set per-agent defaults with `AgentBuilder::turn_limits`. The default loop
  also enforces these in hosted chats. Each turn takes the stricter value of
  each configured and requested limit. Omitted fields add no restriction.
  The existing model cap (eight by default) and stricter published cap still apply.
- `max_calls` charges one unit per model attempt including preflight and one per
  tool invocation. `max_model_calls` and `max_tool_calls` cap each separately.
  Zero prohibits the corresponding work. A batch must fit in full. With two total
  calls a model can request one tool, which runs, then the turn reports
  `BudgetExhausted` with model finish `ToolCalls`. With three, the model can
  finish. Earlier effects remain in place. Avoid blind retries.
- The earliest absolute `deadline_unix_ms` wins across the turn, invocation
  and `TurnInput::with_control`. Cancellation and deadlines are cooperative.
  A blocking provider or tool may run to completion before control is checked.
  Limits cover a single default loop. Nested runs and transport retries have
  separate accounting.
- `TurnInput::with_output_schema` compiles the local bounded JSON Schema subset
  before inference, adds a prompt instruction and checks final text locally.
  An invalid schema fails before inference. A nonconforming response returns
  `InvalidOutput` with no successful text. This requires no native provider
  structured-output support.

## Authorized tool receipts

Run `cargo run --locked -p agent360-sdk --example receipts` to compare a
[registry invocation](../packages/sdk/examples/receipts.rs) with a turn.

The default loop creates one `ToolRegistry` per turn. Attached tools are the
upper bound. `AgentBuilder::tool_policy(ToolPolicy::default().only(["lookup"]))`,
Studio exclusions and model tool choice can narrow the advertised set.
Use `require_approval(name)` with `approvals(lookup)` to protect a tool. Without
a lookup, a protected tool fails closed. Configure the same policy on
`AgentPolicy::execution.tools` for a low-level agent.

The trusted lookup returns the previously approved `ToolRequest` and an
absolute expiry in milliseconds. Match the application, caller, conversation,
agent, run, step, attempt, generation, unique turn, call ID, name and exact
JSON arguments. Never construct a grant from unreviewed model data. The
lookup runs during batch admission and again just before each invocation.
Keep it fast and free of effects. This synchronous contract supports host
decisions within a turn. Use workflow review for durable human approvals.

Each batch must pass ID uniqueness, allowlist, registered JSON Schema,
typed validation and approval checks before the first effect. An opaque
`AuthorizedCall` is consumed once. A `ToolReceipt` contains the private request
and its result. Declared output schemas are checked before reuse. Legacy tools
without an output schema return arbitrary JSON. Failure stops remaining calls
and cannot undo earlier effects. Direct `Tool::invoke` remains a trusted
low-level operation outside the agent loop.

## Ordered processors

Use `AgentBuilder::processor` to register a trusted synchronous `Processor`
or closure. The [offline example](../packages/sdk/examples/processors.rs)
runs with `cargo run --locked -p agent360-sdk --example processors`.
Processors see a read-only `Frame` with the effective model, optional tool
name and private JSON value. Each stage runs them in registration order.

| Stage | Frame value | Timing |
| --- | --- | --- |
| Input | User text, including selected history for hosted loops | Once at loop entry |
| Context | Effective system instructions | Before the model request is built |
| Model | Current processed user text | Before each provider attempt |
| Tool | One complete argument object | For the full batch before any invocation |
| ToolResult | Validated JSON result | Before history or model reuse |
| Output | Final response text | Before final schema validation |

Return `ProcessorDecision::Allow`, `Deny`, or `Redact` with JSON pointers.
The empty pointer masks a whole text frame. For a tool object, use a path
such as `/contact/email`. The engine replaces each selected value with
`[REDACTED]` in place. Later processors see only the modified frame. A
missing pointer, an empty list or a denial stops processing. Changes must
still pass schemas and match the approval. Masked tool data stays masked in
the next model request and in conversation tool history. A result denial
cannot roll back an effect.

Policy telemetry contains outcomes and reason codes. Keep raw frames out
of custom logs. This operates inside the default loop. It does not rewrite
earlier user messages, workflow inputs or receipts stored before loop entry.
An independent occurrence of a secret in a different frame needs its own
rule. Apply ingestion policy before dispatch for data that must never persist.

## Concurrent SDK sessions

```rust
let session = host.session("helper", caller.clone(), "thread")?
    .busy_policy(BusyPolicy::Queue);
let id = session.submit("hello", "request-1").await?;
let run = host.run_handle(id, caller).inspect()?;
```

The host supplies a verified caller. Sessions bind that caller, agent and
thread at creation. `Session` and `Chat` share the same implementation.
Within one host, all local agents sharing a caller and thread serialize sends.
Different callers or threads proceed independently. The default FIFO queue
orders requests by lock acquisition attempts. Dropping a queued future removes
its place. Dropping a started request leaves its blocking worker in control of
the thread until dispatch returns. Dispatch rechecks current authorization
after waiting. Already started work has its own cancellation controls.

Choose `BusyPolicy::Reject` to avoid waiting behind another send. A new
request on a busy thread returns `session busy`. An exact retry can recover
a stored run ID even during execution. Until the run is recorded, retry the
same key after contention clears. Inspect run status separately from acceptance.
An ordinary submission waits for dispatch to return.

Choose a nonblank, opaque request ID before sending. Keep the same text and
ID on retries. The receipt includes application, caller, local trigger,
agent, surface, thread and request ID. Changed text or a changed conversation
conflicts. `Chat::send` and `prompt` generate fresh IDs. To retain receipts
across restarts, configure shared persistent run and conversation storage.
The FIFO queue lives in memory within one SDK host. Independent hosts,
direct application dispatch and external adapters do not join that queue.
Use caller-side backpressure or reject mode to limit waiting requests.

## Scoped registration discovery

Run `cargo run --locked -p agent360-sdk --example registry` for an offline
[host example](../packages/sdk/examples/registry.rs). A trusted host derives
`DiscoveryScope::Only(&keys)` from verified application grants. An empty set
shows nothing. Reserve `All` for full readers. Use a fresh view per request.
The detached view cannot revoke a copy already returned and confers no execution
rights. Existing direct application access and local CLI inventory remain trusted.

`Host::registry` and `Application::registry` return exact, case-sensitive
`kind/id` keys in lexical order through descriptor kind and ID. Resolve a single
key with `registry.resolve("agent/sales")`. Agents, executors and workflows
share the existing executable namespace. Tool keys are separate. All entries
carry the application release. Workflow versions use the graph revision, others
use the release. This describes registered code independently of editable Studio
generations. Only tool entries include structural schema projections, with
optional output. Raw instructions, settings, annotations and defaults are omitted.

Studio-authenticated `GET /v1/admin/registry` returns a `components` array.
Append `?key=agent%2Fsales` to return one `component`. The server derives
visibility from Studio component grants. Unknown and hidden keys both return
the same 404. This endpoint has no chat-token access or request-supplied grants.
The list is unpaginated and intended for application-sized registries.

## Terminal and HTTP compatibility

Prefix CLI operations with `gtm-agents start-cli` in the GTM example.
Use `agents --help`, `workflows --help` or `runs --help`. Append `--json`
to emit one JSON result on success. Progress and failures go to stderr.
Check the exit code before parsing. The terminal runs as the configured local user.
HTTP uses the configured identity verifier. A thread, event or run ID never proves ownership.

| Operation | Grouped | Existing command | HTTP under /v1 |
| --- | --- | --- | --- |
| Discover | agents list, workflows list | list [agents, workflows, tools, mcp-servers, surfaces or triggers] | — |
| Stateless | agents prompt KEY TEXT | agent KEY TEXT | — |
| New chat | agents chat KEY TEXT | message KEY EVENT THREAD TEXT with supplied IDs | POST /agents/{agent}/chat |
| Continue or replay | agents chat KEY TEXT --event EVENT --thread THREAD | message KEY EVENT THREAD TEXT | POST /agents/{agent}/chat or /chat/stream with explicit IDs |
| Start workflow | workflows run KEY RUN_ID JSON | workflow KEY RUN_ID JSON | — |
| Inspect | runs inspect ID | inspect ID | GET /runs/{run} or /runs/{run}/events for SSE |
| Cancel | runs cancel ID | cancel ID | POST /runs/{run}/cancel |
| Children | runs children ID [OFFSET] [LIMIT] | children ID [OFFSET] [LIMIT] | GET /runs/{run}/children |
| Retry | runs retry-child ID CHILD | retry-child ID CHILD | POST /runs/{run}/children/{child}/retry |
| Review | runs approve ID STEP allow or deny | approve ID STEP allow or deny | — |

The 13 HTTP method/path pairs are unchanged. The remaining routes are public GET /health,
authenticated GET /v1/metrics and GET /v1/agents/{agent}/slack/manifest,
verified POST /v1/webhooks/{trigger}, and signed Slack POST callbacks under
/v1/slack/{surface} at /agents/{agent}/events and /interactivity.
Availability depends on installed adapters. SSE reports workflow events, with
Last-Event-ID for reconnection. Run inspection and controls enforce ownership or
operator permissions. Review requires the assigned reviewer.

Use content alone for a fresh chat. The short response includes event_id, thread,
conversation, run_id, status and content. Use both event_id and thread for explicit
requests, which retain the original full dispatch response. Keep the same thread
and change the event ID for a new turn. For safe retries after a lost response,
choose both IDs before sending. Never retry an ambiguous content-only send blindly.

Treat malformed input (including partial IDs), failed authentication, inaccessible
runs, conflicting events and execution failures separately. Check HTTP status first
(422 for invalid JSON shape, 401 for failed chat identity, 400 for application
validation). Check run status even on successful transport. Provider errors retain
ProviderErrorKind. Avoid logging headers, credentials or request bodies.
See [GTM fixture commands](../apps/examples/gtm-agents/README.md) and
[run control](RUN_CONTROL.md).

## Scope and measurement

[Root export inventory](API-EXPORTS.md) compares rustdoc at 9a4b439 with this change.
The default discovery set moves from 139 SDK root names to 15 prelude names.
The full SDK root grows to 149. Across eight library roots the sum grows from 300
to 310, counting reexports in each crate. All old names remain available.
Three command groups cover ten actions alongside nine legacy verbs (including help).
There are no scheduled removals. Reassess flat command aliases after adoption.

Count explicit setup responsibilities in the equivalent examples below, excluding
business logic, execution and imports. Each comma-separated entry counts once.
Prerequisites such as the provider instance and workflow nodes are shared.

| Journey | Existing | Builder |
| --- | --- | --- |
| Stateless prompt | MemoryRunStore, Application, Agent, register_agent (4) | Model, AgentBuilder (2) |
| Typed tool on that agent | request type, function, register, attach (4) | annotated function, attach via register (2) |
| Local chat | AgentPolicy, state store, surface, trigger, workflow, route, caller (7) | short_term_memory, chat (2) |
| Typed graph | input contract, output contract, nodes map, entry ID, Graph, validate (6) | WorkflowBuilder, contract, steps, build (4) |
| In-memory chat host with built agent | store, ApplicationConfig, registration, conversation store, route, Application (6) | ApplicationBuilder, agent, build (3) |

The counts describe the short paths. Advanced deployments still need explicit
identity, channel and storage choices. SDK composes application, provider, storage
and adapter crates. Macros generate SDK calls without depending on the SDK.
See the [generated settings inventory](../apps/examples/gtm-agents/.env.example)
and [Compose settings](../.env.example). Explicit overrides take precedence over
environment values and defaults. Keep real keys out of tracked files.

## Verification

Run `cargo test --workspace --locked` for SDK facade, compile-fail macros,
adapter platform, terminal, Slack and persistence fixtures. Then run
`cargo build --workspace --locked` and `python3 scripts/check-public-api.py`.
The script runs all three binaries, starts a loopback server on a temporary port,
compares CLI and HTTP records, replays an event, shuts down and removes its database.

### Failure mapping

| Category | SDK signal | HTTP | Terminal |
| --- | --- | --- | --- |
| Invalid configuration or input | build or validation Error | startup refusal, 400 or 422 | startup or usage error, nonzero |
| Authentication | verifier rejects credentials | 401 | local identity comes from the host |
| Permission | reviewer or operator check fails | 400 or scoped absence | rejected operation, nonzero |
| Missing resource | lookup Error | 400 for run lookup, 404 for unavailable events | lookup error, nonzero |
| State conflict | inconsistent replay or resolved approval | 400 for conflicting event | rejected operation, nonzero |
| Deadline | StopReason::DeadlineExceeded | inspect stop_reason | inspect stop_reason |
| Cancellation | StopReason::Cancelled | inspect stop_reason | inspect stop_reason |
| Upstream failure | ProviderErrorKind or failed run | dispatch error or failed run | invocation failure or failed run |

Several legacy failures share HTTP 400. In particular, an out-of-scope run looks
absent. Use the operation, returned error and authorized run record together.
Use run_id for correlation and keep event_id for delivery deduplication.
