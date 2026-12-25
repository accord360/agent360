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
