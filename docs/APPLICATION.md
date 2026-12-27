# Application root

Start with `ApplicationBuilder::new("shop").agent(agent).build()?`.
For persistent history add `.storage(db.clone())` with an Arc around an opened
SqliteStore or PostgresStore. Opening the store runs its existing schema checks
and migrations. The default uses in-memory runs and conversations. Long-term
memory requires a separate explicit `.memory(db)` binding even for shared storage.
On the agent use `.long_term_memory(LongTermMemory::new().retention_days(90))`.
Automatic writes require `.write_after_reply(true)`. Pass a server-verified
caller and stable thread to `host.chat("support", caller, thread)?`.
See [SQLite restart and isolation](../packages/sdk/tests/facade.rs).

Use `.surface`, `.trigger` and `.route` for external traffic, and configure
delivery and notification sinks with the corresponding builder methods.
Use `.operator` for trusted run administration and `.run_timeout_ms` to change
the default two-minute deadline. Use `.into_config()?` to attach custom executors.
Keep transport credentials, signed callback verification, telemetry and scheduling
in the launcher. The [GTM project](../apps/examples/gtm-agents/src/agent360_src/project.rs)
shows how to retain the existing bootstrap and attach built agents.

## Registry and launch internals

`agent360_sdk::Application` is the developer-created application registry and
shared runtime. It differs from the per-agent default `AgentLoop` and the independent
core `Executor`. Core remains independent of SDK, runtime and transport adapters.

## Composition

Use `ApplicationConfig::new(store)` and `Application::from_config(config)`, or
incremental registration followed by `validate()`. Configuration explicitly lists
`agents`, `workflows`, `tools`, `providers`, `mcp_servers`, `surfaces`, `triggers`,
`triggered_workflows`. Each agent owns its policy. `executors` is an optional escape hatch for an independent
executor. Normal agent/workflow applications need no custom executor.

Keys are explicit, nonblank and unique within their registration category;
agent/custom-executor/workflow executable keys share a namespace. There is no
implicit discovery. References and graph edges are validated at startup.
`register_mcp_server` and `mcp_servers()` use the same public naming as configuration.
An MCP server currently implements a narrow supplied `McpServer` tool transport;
Agent360 does not provide a complete MCP protocol client or credential manager.

Each Agent owns policy beside its instructions and model/resources; use
`Agent::with_policy` or `AgentOptions::policy`. There is no top-level policy list
or independent runtime policy map. Dispatch reads the registered agent policy,
and startup validates its surface/subagent/model/workflow references.

The root owns runtime settings (application/release/operator principals), component
registration and supplied storage capabilities. Agent configuration owns its
instructions/model/provider/tools and call limits. `AgentPolicy` selects enabled
surfaces, allowed delegates, memory selection and DefaultLoop, Router or Workflow
strategy. Owned `Arc` providers/tools can be shared; borrowed registration remains
available. Workflow code and credentials are not loaded from database records.

The [GTM project](../apps/examples/gtm-agents/src/agent360_src/project.rs)
owns active registrations. The [project configuration](../apps/examples/gtm-agents/src/agent360_src/project.rs)
binds providers, storage, identity, launch settings and recovery plans.
Its [component tree](../apps/examples/gtm-agents/src/agent360_src/) groups
agents, workflows, steps, tools and surfaces. Each agent selects its prompt
and channels. Each workflow owns its topology and review policy.
See [AUTHORING.md](AUTHORING.md) for function-attached attributes and the
[GTM agents layout](../apps/examples/gtm-agents/README.md#application-layout).

### Standard startup

Keep `src/main.rs` at one line for both starter and customized apps.
In `src/agent360_src/project.rs`, return a `Result<Project>` for SDK defaults
or `launch::ProjectSettings` for runtime inputs. To extend a starter,
rename its existing project function to `build` and add the following entry.
The example assumes a custom Audit middleware imported from its own module.

```rust,ignore
pub fn project() -> agent360_sdk::launch::ProjectSettings {
    agent360_sdk::launch::ProjectSettings::from_project("starter", build)
        .server(agent360_sdk::ServerSettings::local().middleware(Audit))
}
```

For conditional inputs use `ProjectSettings::new` as in GTM. Register component factories
from separate modules there. Supply a credential-free inspection constructor
and typed application settings. The SDK chooses one path per command.
Select storage in the inventory and bind trusted values via `launch::Inputs`.
Register `identity(Identity { callers: Some(caller_policy), agents: Some(provider) });`
in `project!`. Caller policy resolves on launch. The optional agent identity
provider handles explicit host token requests.
The GTM policy sets the local caller, demo bearer and Slack member linking.
Add integrations with
`with_slack` and `with_demo`. For example, a public API can use
`.with_server(ServerSettings::local().middleware(Audit).middleware(Quota))`.
Authenticated requests enter Audit then Quota. Rejection stops the chain.
Studio and signed ingress use their own verification. CLI listen overrides
are validated against the selected server policy.

To migrate a named launcher, move settings into project.rs, register custom
implementations there, move shared identifiers into the component tree and
delete the application deployment module after updating test imports.


Use `agent360_sdk::launch!();` for an application with custom deployment inputs. The launcher calls `Application::launch`. The
adapter bootstrap module resolves configuration, opens storage, creates the process
runtime and wires the CLI or API adapters. An app supplies category collections,
deployment intent and trusted identity policy in one `ApplicationDefinition`.
Custom hosts can inject storage or call the direct API and CLI entry points.

```rust,ignore
use agent360_sdk::Application;

Application::launch(application::definition()?)
```

The SDK exports `RunApi`, `api`, `cli`, `incoming` and `outgoing` for transport inspection and advanced adapter setup;
imports from the removed `agent360-server` crate should use `agent360_sdk::api`.

A component can pair `settings::EnvField<T>` declarations with a
`settings::Configured` factory. Add that factory to the application definition
to combine its declarations with storage, API and per-agent Slack declarations.
The launcher resolves typed overrides, environment values and safe defaults
in that order, reports invalid active settings together, and passes the values
to factories. Use `discover-env` for an explicit mode, and `env-example` to
render, check, or update the generated settings block. Both commands work
without opening services or reading live credentials.

`#[agent360_sdk::agent]`, `tool`, `step` and `workflow` annotate executable
functions and generate same-named `register`/`metadata` companions. Input and
successful output types supply schemas and contracts without a second output
declaration. Model resources, policy and graph topology remain explicit.
All authoring macros are implemented in `packages/macros/`; the SDK reexports
them. See [AUTHORING.md](AUTHORING.md) for supported signatures and limits.

| Public path | Behavior |
| --- | --- |
| `components`, `get`, `agent_definition` | Sorted executable list, direct handle, registered agent configuration |
| `invoke`, `get(key)?.execute` | Direct execution without lifecycle records |
| `run`, `get_run` | Original synchronous executor lifecycle snapshots |
| `run_workflow`, `execute_workflow` | Durable or transient graph execution |
| `graph_run` | Inspect inputs/outputs, ordered events, actions and every attempt |
| `dispatch`, `enqueue_event`, `tick` | Common triggered workflow, deduplication and caller policy |
| `decide`, `resume_workflow`, `resume_pending` | Authorized persisted approval and recovery |
| `reconcile_effect` | Authorized operator records verified outcome of an ambiguous action |
| `start_api`, `start_cli` | Start a supplied API adapter or local terminal adapter over this app |

Triggered workflows are explicit `TriggeredWorkflow { trigger, target, workflow,
translate }` registrations in `ApplicationConfig::triggered_workflows`. Incremental
hosts use `register_triggered_workflow`; `has_chat_triggered_workflow` checks a
user-message registration together with its enabled surface and agent policy.
`register_agent_message_workflow` adds the conventional user-message registration;
the agent already owns its policy. Webhook/Cron registrations have no agent target; UserMessage
registrations select a named agent. Payload translation and event deduplication
retain their existing behavior. Identity links are separate from this registry.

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
security sandbox**.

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
by email/display name. Conversation thread mappings and triggered workflows are separate.

Conversations are scoped to application and verified caller, with resolved targets,
actual authors and delegation links. Short-term selection includes ordered messages
and structured atomic tool call/result pairs, including distinct retry attempts.
Trimming never splits a pair. Agent policy controls retention/redaction; specialist
private tool history is not implicitly shared. No internal chain-of-thought is stored.
Long-term memory is off by default. Use `remember` in host code or an explicit
`ComponentCall::Remember` workflow step after a selected event/approval.
`write_after_reply` is explicit opt-in. Execution, conversation and long-term memory
are separate capabilities/namespaces even when using the same database.

Channel enablement belongs to central host configuration, not agent policy.
The application declares surfaces, bootstrap selects Web/Slack modes and registered
Slack connections, and adapters wire listeners/connections once. An agent policy
only permits that agent to use enabled surfaces. Permitting Slack never starts
Slack, resolves a credential or opens a connection by itself; disabled/fixture
host modes remain authoritative. Enabled Slack connections validate their agent,
surface kind, message trigger and per-agent permission before startup.

## Adapters and startup

```rust,ignore
// The executable imports the public SDK and chooses its transport implementation.
let app = Application::from_config(config)?;
app.start_api(agent360_sdk::api::http::ApiConfig::new(listen, identity)).await?;
// Alternative executable mode: app.start_cli(CliConfig::new(args, verified_local_caller))?;
```

`start_api` and `start_cli` delegate through the application layer's generic
`ApiAdapter` and `CliAdapter` contracts. Concrete `ApiConfig` and `CliConfig`
live in adapters and are reexported by the SDK. Application composition stays
transport-independent, and runtime retains lifecycle and workflow execution.
The adapters package separates `incoming::api` (HTTP, webhooks and Slack ingress)
from `incoming::cli` (terminal commands). `outgoing::slack_web` owns the Slack
Web API client and replies. Shared Slack delivery/work contracts live in its
root `slack` module, and process startup stays at the package root. `ApiConfig` starts Axum, mounts health/chat/SSE/inspection/webhook and
configured Slack ingress, and recovers pending graph snapshots. API maintenance
ticks registered Cron schedules every second by default; `ApiConfig::scheduling`
can disable that loop for an external scheduler. Missed ticks use bounded
catch-up batches and persisted event/cursor deduplication. The host supplies
an `IdentityVerifier`. Transport configuration belongs to the adapter. The current
Web adapter selects one configured Web surface/message trigger; named webhook
paths validate registered trigger keys. SSE streams committed execution events with cursor replay. Live chat additionally
emits transient `agent_status` frames through the common lifecycle observer; these
are separate from final content and are not replayed. Slack renders the same
progress in one updated thread message, replaced by the final answer. See
[visible activity](PROVIDERS.md#visible-activity-during-chat) for limits. This is
not model-token streaming.

The Slack adapter offers native Rust HTTP Events/interactivity and Socket Mode.
HTTP validates signatures, timestamps and the URL challenge. Socket Mode obtains an
authenticated TLS WebSocket, acknowledges accepted envelopes and reconnects with
bounded backoff. Both modes share verified workspace/user mapping, dispatch,
approval authorization and durable acceptance. They acknowledge before workflow
execution. The GTM agents example uses a credential-free offline sink in fixture mode.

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
Adapter bootstrap supplies its application key. For application `gtm-agents-demo` and
agent `gtm`, environment settings use `AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_`.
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
starting a Slack transport. See the GTM agents example for a runnable preview command.

`start_cli` offers help, named lists, direct agent invocation, tracked workflow
invocation, common message dispatch, owner-scoped inspection and approval. The
executable supplies a verified local caller. It is a local adapter, without TUI or
remote login. See [GTM agents commands](../apps/examples/gtm-agents/README.md).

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

The example executables install a local stderr subscriber through
`agent360_sdk::observability::init_from_env()`. Set `AGENT360_LOG_FORMAT=text|json`
(default `text`) and `AGENT360_LOG_LEVEL=off|error|warn|info|debug|trace` (default
`info`). Compose forwards both settings. Library hosts install their own subscriber
or explicitly call this helper once; it excludes third-party HTTP/TLS logging even
at trace level. Dependencies do not install a global subscriber automatically.

Instrumentation covers configuration and storage opening, CLI commands, HTTP
response headers (including validation/authentication failures), Slack signature and
installation checks, accepted events/actions, identity creation/linking/resolution,
SQLite/PostgreSQL and memory-store reads/writes, dispatch and runtime execution,
approval/reconciliation, scheduled ticks and outgoing Slack delivery. Synchronous
scopes, async polling and API blocking workers propagate safe context; accepted
Slack events persist their acceptance trace for later execution. Successful storage,
identity and scheduler operations log at debug to avoid poll noise; failures log at
warn. Exceptions, request URLs/queries, message bodies, model prompts, tool arguments,
headers, database keys and credentials are never attached to these signals. CLI
command results and API response bodies are application outputs, not telemetry.

`GET /v1/metrics` requires the same configured API identity verifier as inspection
routes. It returns Prometheus text exposition for process-wide operation/outcome
counts, duration histograms, in-flight operations, scheduled retries and active
WebSocket connections. Metrics use a fixed vocabulary; custom operation/outcome
names aggregate under `other`. No run, user, workspace, request path or trace IDs
become labels. Metrics reset on process restart and combine all applications using
that process; hosts with stronger tenant/operator requirements must restrict this
endpoint with their verifier or a proxy. The ngrok Slack policy does not expose it.

Inspect locally with `docker compose --profile gtm-agents logs -f example-gtm-agents-harness`. For metrics,
use an authenticated HTTP client against `http://127.0.0.1:8000/v1/metrics` with the
configured bearer token; a Prometheus scraper can use its `authorization` setting.
The endpoint takes a snapshot before recording that scrape's own HTTP operation.
HTTP durations end when response headers are ready, including for SSE; they do not
measure the lifetime of the streamed response. Logs contain correlated trace/span
IDs and JSON format is suitable for a local collector. The optional `TelemetrySink`
continues receiving completion signals for caller-owned exporters; no remote
collector, OTLP backend or paid service is configured by this scaffold.

Socket logs distinguish connection attempts, WebSocket handshake success, Slack
`hello` readiness, disconnect/close, idle/heartbeat/ack failures and retry backoff.
Only allowlisted Slack API error/disconnect reasons are logged; raw transport errors
and signed WebSocket URLs are omitted. The connection gauge means an established
WebSocket, while a `hello received; connection ready` log confirms Slack readiness.
Neither proves an event was accepted or a reply delivered. Delivery confirmation,
rate-limited retry and uncertain-send reconciliation have separate logs/metrics.
Model usage/cost metrics, cross-process export, GPU/host resources, queue-depth
gauges and full distributed worker tracing are not implemented.

The fixture model remains deterministic. Live providers and cooperative run control
now have initial implementations; see [run control](RUN_CONTROL.md). See [native provider deltas](PROVIDERS.md#native-provider-deltas) for the optional SDK contract.
Built-in HTTP token streaming, forced custom-code interruption and managed production execution remain future work.
See the [archived design](../openspec/changes/archive/2026-12-20-agent-platform-foundation/design.md)
and [development checks](DEVELOPMENT.md).

## Scheduled child batches and outbound delivery

Applications can register neutral delivery sinks and author bounded dynamic
workflow fan-out. Parents persist a frozen batch and child identities, release
their worker while waiting and retain failed-join reports. Explicit failed-child
retry preserves successful siblings. See [FANOUT.md](FANOUT.md) for the shared
contracts, API/CLI inspection, fixture commands and single-process limits.

[Conversation notifications](NOTIFICATIONS.md) now add explicit existing/new
recipient destinations, live Slack transport binding, webhook fan-out and
replyable canonical history. No recurring live digest schedule is enabled.

## Registry discovery

Use the trusted CLI command `definitions '{"limit":20}'` or authenticated
`GET /v1/admin/definitions?limit=20`. Supply the returned cursor for the next page.
With `key`, the page lists placements. Choose `direction=incoming` for where-used
or `direction=outgoing` for dependencies. A retained snapshot ID opens the pinned
inventory in the same workspace. Changing visibility, selection or release invalidates
a cursor. The discovery route never includes source paths or grants execution.

The legacy registry and its exact keys are unchanged. The project projection adds
explicit functions, app integrations, skills, server-qualified operations, steps and
placements. Existing agents, workflows and tool contracts retain their names.
Unidentified legacy items stay separate. Source review remains a separate permission.

### Model profile contracts

For an authorized agent the Studio detail response adds `profiles`. Playground
uses `identity.profiles` and the source schema uses `profiles`. Ignore missing
or null metadata on direct bindings. The existing `model`, `choices` and
Playground `models` strings are opaque selections. Submit exactly the returned
value in `{"model":"<selection>"}` or a Playground draft. Never send a provider
model ID in place of a named selection. Old raw IDs remain valid on direct
bindings. Historical IDs with one equivalent default can resolve. If ambiguous
or different, review an explicit selection. Old versions remain readable.

For named profiles, `eligible[]` includes `key`, `label`, `value` (key@revision),
`revision`, concrete `model`, nonsecret binding and adapter identity, evidence
scope, effective generation options, ceilings and preferences. A reviewed
agent limit may further reduce calls. `excluded[]` carries only an approved key
and safe reason. Empty eligible lists require a settings or evidence review.
Reload stale plans before testing, reviewing or publishing. Confirmations bind
the request and profile resolution. A generation pins its original selection
and settings. Retry, resume and restore recheck current permission and digest
and stop if the exact binding is unavailable. No credential or client is
serialized. Shared source changes require reviewing all dependent model
references and the rebuilt settings before deployment.
