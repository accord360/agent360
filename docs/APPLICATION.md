# Application root

`agent360_sdk::Agent360Harness` is the developer-created application registry and
shared runtime. It differs from the per-agent default `Harness` and the independent
core `Executor`. Core remains independent of SDK, runtime and transport adapters.

## Composition

Use `HarnessConfig::new(store)` and `Agent360Harness::from_config(config)`, or
incremental registration followed by `validate()`. Configuration explicitly lists
`agents`, `workflows`, `tools`, `providers`, `mcp_servers`, `surfaces`, `triggers`,
`bindings` and `policies`. `executors` is an optional escape hatch for an independent
harness. Normal agent/workflow applications need no custom executor.

Keys are explicit, nonblank and unique within their registration category;
agent/custom-executor/workflow executable keys share a namespace. There is no
implicit discovery. References and graph edges are validated at startup.
`register_mcp_server` and `mcp_servers()` use the same public naming as configuration.
An MCP server currently implements a narrow supplied `McpServer` tool transport;
Agent360 does not provide a complete MCP protocol client or credential manager.

The root owns runtime settings (application/release/operator principals), component
registration and supplied storage capabilities. Agent configuration owns its
instructions/model/provider/tools and call limits. `AgentPolicy` selects enabled
surfaces, allowed delegates, memory selection and DefaultLoop, Router or Workflow
strategy. Owned `Arc` providers/tools can be shared; borrowed registration remains
available. Workflow code and credentials are not loaded from database records.

| Public path | Behavior |
| --- | --- |
| `components`, `get`, `agent_definition` | Sorted executable list, direct handle, registered agent configuration |
| `invoke`, `get(key)?.execute` | Direct execution without lifecycle records |
| `run`, `get_run` | Original synchronous executor lifecycle snapshots |
| `run_workflow`, `execute_workflow` | Durable or transient graph execution |
| `graph_run` | Inspect inputs/outputs, ordered events, actions and every attempt |
| `dispatch`, `enqueue_event`, `tick` | Common trigger binding, deduplication and caller policy |
| `decide`, `resume_workflow`, `resume_pending` | Authorized persisted approval and recovery |
| `reconcile_effect` | Authorized operator records verified outcome of an ambiguous action |
| `start_api`, `start_cli` | Start a supplied API adapter or local terminal adapter over this app |

## Graphs and recovery

`Graph` has typed Serde input/output contracts, named versioned nodes, explicit
edges/routes, parallel branches with named joined outputs, and a global step bound.
`TypedTask` implements a Rust function boundary. `CallTask` invokes a registered
model, agent, tool, workflow, delegate, MCP tool or explicit memory persist operation.
Agent steps call the agent directly, without re-entering user-message dispatch.
Custom routing consumes explicit output and its decision is saved with that output.
Parallel joins use branch names, independent of completion order; `Input::Named`
selects named joined outputs or previous completed nodes in its lexical scope.

`PythonFunction` calls a configured packaged function in a separate process. It
checks the exact interpreter version and installed pinned requirements, validates
JSON I/O, bounds output and execution time, and uses an explicit environment.
Unix process-group cleanup is implemented. This is trusted code execution, **not a
security sandbox**. The [workflow lab](../apps/examples/workflow-lab/README.md)
demonstrates Python, parallel named joins, a bounded custom loop and approval across
separate processes.

Execution snapshots pin application/release/workflow/node references and save
concrete per-attempt input, output or error, status and timestamps. Approval stores
the exact action and continuation together; authorized decisions are consumed once
through compare-and-swap. Paused executions keep no worker/span alive. Pure or
explicitly idempotent tasks can retry; a potentially committed `Reconcile` effect
requires an authorized verified outcome before proceeding. The external service
must enforce the supplied idempotency/reconciliation boundary. Arbitrary external
side effects are not guaranteed exactly once. There are no distributed leases or
production worker scheduler in this slice.

## Identity, conversation and memory

The host authenticates callers and passes `VerifiedCaller`; the type is a trust
boundary, not an authentication implementation. Runtime stores minimal app-scoped
users and explicit surface-account links. A link is scoped by named surface,
installation/workspace/account and external user ID. Links cannot transfer or merge
by email/display name. Conversation thread mappings and trigger bindings are separate.

Conversations are scoped to application and verified caller, with resolved targets,
actual authors and delegation links. Short-term selection includes ordered messages
and structured atomic tool call/result pairs, including distinct retry attempts.
Trimming never splits a pair. Agent policy controls retention/redaction; specialist
private tool history is not implicitly shared. No internal chain-of-thought is stored.
Long-term memory is off by default. Use `remember` in host code or an explicit
`ComponentCall::Remember` workflow step after a selected event/approval.
`write_after_reply` is explicit opt-in. Execution, conversation and long-term memory
are separate capabilities/namespaces even when using the same database.

## Adapters and startup

```rust,ignore
// The executable imports the public SDK and chooses its transport implementation.
let app = Agent360Harness::from_config(config)?;
app.start_api(agent360_server::http::ApiConfig::new(listen, identity)).await?;
// Alternative executable mode: app.start_cli(CliConfig::new(args, verified_local_caller))?;
```

`start_api` accepts the SDK's generic `ApiAdapter`, keeping SDK independent of the
server crate. `ApiConfig` starts Axum, mounts health/chat/SSE/inspection/webhook and
configured Slack ingress, and recovers pending graph snapshots. API maintenance
ticks registered Cron schedules every second by default; `ApiConfig::scheduling`
can disable that loop for an external scheduler. Missed ticks use bounded
catch-up batches and persisted event/cursor deduplication. The host supplies
an `IdentityVerifier`. Transport configuration belongs to the adapter. The current
Web adapter selects one configured Web surface/message trigger; named webhook
paths validate registered trigger keys. SSE streams committed execution events and
supports cursor replay; this is not model-token streaming.

The Slack adapter offers native Rust HTTP Events/interactivity and Socket Mode.
HTTP validates signatures, timestamps and the URL challenge. Socket Mode obtains an
authenticated TLS WebSocket, acknowledges accepted envelopes and reconnects with
bounded backoff. Both modes share verified workspace/user mapping, dispatch,
approval authorization and durable acceptance. They acknowledge before workflow
execution. The sales example uses a credential-free offline sink in fixture mode.

`SlackWebDelivery` provides the shared Rust Web API client and SQLite/PostgreSQL
compatible reply queue. It can discover the workspace from the authenticated bot token, checks it at startup, posts replies and
approval buttons to the recorded thread and honors Slack's retry window. An
unconfirmed send requires an operator to check that thread and call
`reconcile_reply` with the verified outcome before any resend. Hosts may also
provide their own `SlackDelivery`. Local protocol fixtures pass. Live
Slack connectivity and outgoing delivery require a dedicated installation check.

The API adapter accepts named `SlackConnections`. Create a distinct connection
with `connections.add_agent(agent, SlackConnection::new(surface, mode))`
and pass the registry and state store to `ApiConfig::with_slack_connections`.
The harness supplies its application key. For application `sales-demo` and
agent `sales`, environment settings use `AGENT360_SLACK_SALES_DEMO__SALES_`.
Use lowercase kebab-case keys for implicit names or set an explicit prefix.
The adapter resolves namespaces, validates credentials and discovers the
workspace for each bot. `required_environment` lists the keys for a connection.
A host can override the prefix or the HTTP public base URL. Separate connections
require separate surface keys, so identity links and replies remain scoped.

Each Slack app routes events and approvals only to its own registered agent.
Other agents need their own connection, even when they use the same workspace.

The authenticated `GET /v1/agents/{agent}/slack/manifest` endpoint returns the
requested agent's Slack app manifest. The renderer uses public agent metadata
and configured callback origins. Preview connections generate a manifest without
starting a Slack transport. See the sales example for a runnable preview command.

`start_cli` offers help, named lists, direct agent invocation, tracked workflow
invocation, common message dispatch, owner-scoped inspection and approval. The
executable supplies a verified local caller. It is a local adapter, without TUI or
remote login. See [sales commands](../apps/examples/sales-agent/README.md).

## Storage and observability

`MemoryRunStore`, `SqliteStore` and `PostgresStore` implement run snapshots and
versioned state. Migrations are in `packages/storage/migrations`; PostgreSQL accepts
a caller-created client for TLS, while `connect_local` is explicitly local NoTLS.
These adapters store authorized execution payloads, so hosts must configure access
and retention. The database does not hold workflow code or credentials.

All instrumentation names and keys live in `packages/core/src/telemetry.rs`.
Caller-installed tracing subscribers and an optional telemetry sink receive
structured operations, outcome counts and durations. A validated W3C context follows
ingress, dispatch, branches, tasks and outcome. Resume persists only propagation
metadata separately and starts new child spans with the same trace ID. Metrics use
operation/outcome labels, without trace IDs, bodies, prompts, args or raw user IDs.
Telemetry has no mandatory remote backend.

The fixture model remains deterministic. Live model providers, model-token
streaming, cancellation, GPUI and managed production execution remain future work.
See the [active design](../openspec/changes/agent-platform-foundation/design.md)
and [development checks](DEVELOPMENT.md).
