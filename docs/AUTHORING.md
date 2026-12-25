# Function-based authoring

Start with the [runnable quickstart](../packages/sdk/examples/quickstart.rs).
Import `agent360_sdk::prelude::*`. Annotate a function taking named parameters
with `#[tool(args)]` and attach it with `.tool(echo::register())`. The macro
generates the request schema. Return a serializable value or SDK Result.
Use `agent.prompt(text).await?` for a stateless call. To keep recent turns,
set `.short_term_memory(8)` before build, then retain the same
`let mut chat = agent.chat()?;` across calls to `chat.prompt(text).await?`.
Each new chat is isolated. Use a Tokio runtime for either path.

## Registration and schema checks

Use `ApplicationBuilder::into_config()` followed by `config.validate_manifest()`
to collect top-level key diagnostics before starting a host. See the
[registry example](../packages/sdk/examples/registry.rs). The configuration
is the project manifest. The check keeps exact names, rejects whitespace-only
keys and reports duplicate executable or tool declarations. Host construction
also performs this check and validates graph and attached tool contracts.

For equivalent Rust types, `#[tool]` and `inferred_tool` share the
`component_metadata` generator. It derives input schemas for deserialization
and output schemas for serialization. Round-trip full `ComponentMetadata` as
JSON in trusted authoring tools. The [scoped discovery API](API.md#scoped-registration-discovery)
exposes only structural fields. Schemas describe the Rust declaration and do
not provide a separate runtime JSON Schema validator.

A tool may be attached to several agents and also registered once globally.
Each agent may attach its name only once. The same key must have identical
input schema JSON and agree on all declared output schemas. A legacy tool
can omit its output schema. Registration checks compare JSON values, not
semantic equivalence between differently expressed schemas. An attachment
does not register a global invocation target or grant execution rights.

## Sequential workflows

Start with a typed entry and attach each step in execution order. The compiler
checks the output of each step against the next input. The builder derives
the root input, transitions and final output. Specify the effect and use
stable names for persisted steps. Use explicit nodes for branching and joins.

```rust
use agent360_sdk::{Effect, Graph, Result, WorkflowBuilder, step};

#[step]
fn length(text: String) -> Result<usize> { Ok(text.len()) }

#[step]
fn describe(size: usize) -> Result<String> { Ok(size.to_string()) }

fn measure() -> Result<Graph> {
    WorkflowBuilder::new("measure")
        .then(length::step(Effect::Pure))
        .then(describe::step(Effect::Pure))
        .build()
}
```

Use `MessageAgent::new(registration).surface(binding)` to select inbound
channels. Pass it and the graph to `ApplicationBuilder::on_message`. A host
that receives a bootstrap configuration can use `agent.on_message(config, graph)?`.
For a named agent call see [the shared response step](../apps/examples/gtm-agents/src/agent360_src/steps/generate_response.rs)
and [GTM approval](../apps/examples/gtm-agents/src/agent360_src/workflows/gtm.rs).
The [SQLite compatibility test](../apps/examples/gtm-agents/src/application/compatibility.rs)
reopens a pending approval created through the original registration API.

## Advanced authoring

Applications import authoring attributes from `agent360_sdk`. All authoring macro
implementations, including compatibility function-like macros, live in
`packages/macros/`. The SDK reexports them; application-layer helpers implement
registration, schemas and execution. The macros package depends on Rust parsing
libraries, never on SDK, adapters or runtime. There is no global inventory.

## A tool is an ordinary function

```rust
use agent360_sdk::{JsonSchema, Result, tool};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
struct Request { seats: u32 }

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
struct Quote { monthly_usd: u64 }

/// Estimate monthly seat pricing.
#[tool]
fn quote(request: Request) -> Result<Quote> {
    Ok(Quote { monthly_usd: u64::from(request.seats) * 25 })
}

// In application configuration:
let (key, tool) = quote::register();
let metadata = quote::metadata();
// Tests can also call quote(Request { seats: 30 }) directly.
```

The original function and a same-named companion module coexist in Rust's value
and type namespaces. `register` explicitly creates the adapter; `metadata`
returns name, description, input schema and successful output schema. Function
names supply default keys and doc comments supply descriptions. Override them
with `#[tool(name = "seat-quote", description = "Estimate a quote")]`.
All four attributes support these options, including constant expressions. If
the SDK dependency is renamed, supply `sdk = your_sdk_alias` on the attribute.

Errors remain execution failures; the schema describes the `Ok` type, never the
whole `Result`. Input schemas use deserialization semantics, output schemas use
serialization semantics. Tool schema constraints describe the handler; Serde and
handler validation enforce input at execution, rather than a general JSON Schema
validator. Schema derives must be supplied on user-defined types.

## Steps and explicit workflows

`#[step]` accepts `fn(Input) -> Result<Output>` or
`fn(Input, &StepContext<'_>) -> Result<Output>`. Register it using `StepOptions`:

```rust,ignore
#[agent360_sdk::step]
fn reply(input: String, context: &agent360_sdk::StepContext<'_>)
    -> agent360_sdk::Result<String>
{
    context.call(0, input)
}

let node = answer::register(agent360_sdk::StepOptions {
    version: "1".into(),
    input: agent360_sdk::Input::Previous,
    next: agent360_sdk::Transition::End,
    effect: agent360_sdk::Effect::Pure,
    reviewer: None,
    references: vec![agent360_sdk::ComponentCall::Agent { key: "gtm".into() }],
});
```

`StepContext` carries the current invocation and permits indexed calls to declared
component references. Application startup validates these references. Its typed
`call` handles synchronous results. Keep `tasks::CallTask` for nested workflows
or agents that can pause for approval; it preserves the runtime's `Awaiting`
continuation. Complex tasks can still implement `GraphTask` directly.

`#[workflow]` annotates the workflow's **executable entry handler**, not a graph
factory. Its signature follows the step rules. It can validate or transform the
root input. `register(WorkflowOptions)` supplies the explicit graph version, entry
step options, remaining nodes and execution bound, returning `Result<(String,
Graph)>`. The entry always consumes `Input::Root` and uses the workflow key as
its node ID. Duplicate node IDs and invalid edges are rejected.

The entry's input type supplies the graph input contract. Its successful return
type supplies both the entry output contract and required final graph output
contract. Intermediate nodes may have other types, but the final result must
satisfy that output contract. This is a graph-entry authoring model; arbitrary
Rust function bodies are not translated into durable graph topology.

Edges, routing, parallel joins, effects, versions, approval reviewers and maximum
steps remain explicit. Retries continue to use the existing explicit runtime
resume/reconciliation API; attributes add no automatic retry policy. Runtime
checkpointing records the entry handler just like any other step and does not
repeat a completed entry during approval continuation. Step/workflow output types
need `DeserializeOwned` as well as `Serialize` to validate checkpoint contracts.

See `apps/examples/gtm-agents/src/application.rs` for complete registration of
annotated entry handlers and shared answer steps. The example graphs use version
2 because their new validation entry precedes `answer`; existing version-1
checkpoints are not migrated automatically.

## Agents retain explicit model configuration

```rust,ignore
/// Qualify an incoming lead.
#[agent360_sdk::agent]
fn gtm(input: String, context: &agent360_sdk::AgentContext<'_>)
    -> agent360_sdk::Result<String>
{
    context.complete(&input)
}

config.agents.push(gtm::register(agent360_sdk::AgentOptions {
    instructions: "Use qualify_lead and report the next step.".into(),
    model: "fixture/gtm".into(),
    provider: provider.clone(),
    tools: vec![qualification_tool.clone()],
    max_model_calls: 8,
    model_options: agent360_sdk::GenerationOptions::default(),
    policy: agent360_sdk::AgentPolicy::default(),
}));
// The agent owns its policy; trigger routing remains in config.triggered_workflows.
```

`AgentContext::complete` runs the configured bounded model/tool loop and retains
its tool exchanges and trace context even if the handler subsequently fails.
The handler can prepare input or validate results. Registration preserves the
agent kind, public metadata and model settings in the application registry.
`AgentContext::new` supports direct handler tests with supplied resources.
`model_options` carries shared generation, thinking and reasoning controls; see
[provider configuration](PROVIDERS.md) for model-specific support and limits.

The executor boundary remains text based: `String` inputs receive raw text;
other owned types deserialize from JSON. String outputs remain text and other
outputs serialize to JSON text. Graph component calls to agents still use the
existing string response contract. These attributes do not add structured model
output, async execution, token streaming or new providers. Run control is supplied
through Invocation; see [RUN_CONTROL.md](RUN_CONTROL.md).

## Central application configuration

The GTM example declares its components in
[agent360_src/](../apps/examples/gtm-agents/src/agent360_src/).
Each agent selects the surfaces it uses. Workflows own topology and approvals.
Keep shared steps under steps and agent-specific helpers in the agent file.
The [module index](../apps/examples/gtm-agents/src/agent360_src.rs) connects
the Rust modules. The [host](../apps/examples/gtm-agents/src/application.rs)
registers them with providers, storage, triggers, identity, Slack connections,
runtime releases and launch defaults. Stable shared
identifiers are grouped in `constants.rs`.

`Application::launch(application::definition()?)` uses adapter-owned bootstrap exposed by SDK.
`packages/adapters/src/bootstrap` resolves settings, storage and trusted identity,
assembles the application and selects its CLI/API mode. There is no separate
bootstrap package or SDK-owned bootstrap implementation. Transport lifecycle stays in `agent360-adapters`:
`incoming::api`, `incoming::cli` and `outgoing::slack_web`, with neutral Slack
contracts at the adapters root. `Application` is the registry/dispatch facade;
`ApplicationConfig` its configuration; `AgentLoop` the model/tool executor.

Agent policies are configured beside instructions/model/provider/tools through
`AgentOptions::policy` or `Agent::with_policy`. They control surfaces, delegation,
history, memory and strategy. The application validates and enforces the policy
on the registered agent; it has no second top-level policy list or policy map.

Supported handlers are synchronous, safe, nongeneric free functions with one
owned input and an explicit `Result<Output>` return type. Agents also require a
borrowed `AgentContext`; steps/workflows may borrow `StepContext`. Methods,
borrowed I/O, async functions and custom result aliases not spelled `Result`
are unsupported and receive compile errors. Tool errors use Agent360's `Error`.
The compatibility `typed_tool!` and `agent_registration!` forms remain available
through the SDK, implemented only in the macros package. Low-level helpers and
manual registration remain available for advanced cases.

## For Each

Use a transition on an existing node to run one task per item. The body can
be a normal step or a `CallTask(ComponentCall::Workflow { ... })`. Both the
body and the collection step consume `Input::Previous`. Set the body's next
transition to `Transition::Next("collect".into())`. Register all three nodes
using `WorkflowBuilder::steps`.

```rust
use agent360_sdk::{ForEach, Transition};

let sequential: Transition = ForEach::list("review", "collect").into();
let parallel: Transition = ForEach::list("review", "collect")
    .parallel(3)
    .collect_errors()
    .into();
let numbers: Transition = ForEach::range(10, 0, -2, "review", "collect").into();
```

List iteration takes the source task's JSON array. Integer ranges use a fixed
start, exclusive end and signed nonzero stride. The source task still executes.
An empty sequence passes an empty array to the collection step. Allow one
graph step per item plus the source, collection and any other nodes.

Execution defaults to one item at a time. Parallel windows start at most 32
tasks per transition. Results follow input order. On failure, started tasks
finish before the run stops. Retry reuses completed indexed checkpoints.
Approvals pause unfinished work. Change the workflow version when changing
a plan. A changed persisted iteration plan is rejected on resume.

By default the collection receives an array of outputs. With
`collect_errors()` it receives objects containing `index` and either
`output` or `error`. Collected failures are final for that run. Cancellation,
approval denial and ambiguous effects requiring reconciliation still stop
execution. Keep handler errors safe for downstream consumption.

The [GTM batch example](../apps/examples/gtm-agents/src/agent360_src/workflows/pipeline.rs)
uses the existing follow-up workflow once per review. It has no external
trigger or message delivery. Its 66-step budget allows up to 64 reviews.

## SDK messaging

Use a terminal Reply to continue a verified DM or authorized shared thread. The host sets shared visibility with `set_shared_reply_policy` and verifies private Slack routes with `set_private_reply_policy`. Notify starts one new private conversation. Notify Group preflights a batch of 2–16 distinct users before starting independent deliveries. Bind the notification route and authorize the initiating service account first. A webhook or scheduled job can supply Notice values without a reply thread.

```rust
use agent360_sdk::{WorkflowBuilder, messaging::{
    reply, notify, notify_group, Mode, Content, Destination, Notice,
}};

let private = WorkflowBuilder::new("private-reply")
    .then(reply("respond").mode(Mode::Auto))
    .build()?;
let shared = WorkflowBuilder::new("channel-reply")
    .then(reply("respond").mode(Mode::FinalOnly))
    .build()?;
let single = WorkflowBuilder::new("reminder")
    .then(notify("send", "slack-notifications"))
    .build()?;
let batch = WorkflowBuilder::new("reminders")
    .then(notify_group("send", "slack-notifications", 16))
    .build()?;


app.set_surface_converter("web", agent360_sdk::messaging::ReactWeb)?;
app.set_surface_converter("slack", agent360_sdk::messaging::Slack)?;
```

Use .text() for a preceding String step or .producer(callback) for complete A2UI frames or literal text deltas. Auto streams only with an incremental producer, client and converter. StreamRequired fails closed. FinalOnly buffers the result. Resume an authenticated stream with X-Agent360-Content-After set to the last received reply sequence. Reconcile interrupted runs against stored frames and delivery receipts before retrying. A disconnected client can reconnect without starting another turn.

Content::text normalizes to A2UI 1.0. Content::a2ui_v1 accepts an ordered message list and an accessible summary. The offline Basic Catalog profile supports Text, Row, Column, Card and event Button with local data bindings. Limit a surface to 64 nodes, 64 frames and 3000 bytes per text field. Register event handlers separately. A summary can replace unsupported content only with explicit allow_text_fallback and no required controls.

Implement SurfaceConverter::convert on Validated to consume messages(), summary() or tree(). A wrapper can call ReactWeb.convert(input) and customize its return value. Register the wrapper on the desired surface. The consumer owns styling and delivery. No model or delivery credentials enter the converter. See packages/sdk/tests/messaging.rs for executable examples.

The SDK ships the React consumer in packages/sdk/ui/ReactChat.tsx and as messaging::REACT_CHAT_TSX. Copy it into your Tailwind source tree and map RegistryCard, CardContent and RegistryButton to your local shadcn/ui exports. Pass the converted tree as value. Provide onAction(token) to submit the opaque reference through the authenticated thread. Omit onAction for inert previews. Studio uses the same component.


### Read one message in either format

Reply returns `Reply.content`. Notify returns `NotificationResult.content` alongside `outcome`. Notify Group returns `NotificationReport.children` with each keyed recipient’s own `content` and delivery status. Each content object contains both `text` and `a2ui`. Display one representation. A surface can also use the stored converted `ui` view.

```rust
let reply: Reply = serde_json::from_value(run.output.clone().unwrap())?;
println!("{}", reply.content.text);
let messages = &reply.content.a2ui;
```

For Stream Reply, apply each ordered `content.a2ui` operation once and replace the text snapshot with `content.text`. Text producers emit deltas. Rich producers supply a complete, independently readable `Card.fallback` for the current state on every update, for example “Acme · 12 seats” followed by “Acme · 14 seats”. The SDK checks structure and bounds. Authors ensure the summary accurately reflects the rich state. Completion contains the full ordered A2UI sequence and last text snapshot. Reconcile by run and sequence to avoid a second message.

## SDK workflow controls

Import `agent360_sdk::controls::*`. Pass each returned node to `WorkflowBuilder::step` or `steps`. The first node is the entry. Supply normal application steps for the targets. The SDK owns the four controls and their version 1 identities. The [executable examples](../packages/sdk/tests/controls.rs) run offline with `cargo test --locked -p agent360-sdk --test controls`.

- **Support routing** uses `conditional("route", vec![When::new("/urgent", "escalate"), When::new("/premium", "priority")], "regular")`. If both predicates are true, escalation wins. A missing or nonboolean value fails only when evaluated. Put the most specific condition first.
- **Onboarding** uses `switch("status", "/status", Scalar::String, vec![Case::new("new", "new"), Case::new("existing", "renew")], "other")`. Default handles valid unmatched strings. Boolean and JavaScript-safe integer cases also support exact equality. Use one scalar type, unique cases and at most 64 rows for either routing control.
- **Lead enrichment** uses `iterator("leads", "/leads", "enrich", "done", 2, 3)`. Accept at most three leads, two at a time. The body takes Previous and points to done, which takes the ordered result list. Equal items have distinct indexed checkpoints. An empty list skips enrichment. Reserve room in the graph budget for the control, items and continuation. The concurrency range is 1–32.
- **Sales digest** sets a Parallel transition with branch labels a and b, entries pipeline and renewals, and join digest. Add `collect_with_retries("digest", Transition::Next("deliver".into()), 1)`. If renewals finishes first the result remains `{"pipeline":12,"renewals":3}`. Keys identify entry steps and values are the branches’ final outputs. Legacy joins retain branch labels. Use `collect` for zero retries. Allow up to eight additional attempts for pure task execution errors. Validation, approval, cancellation and ambiguous effects receive no automatic retry. Place delivery after the join. The sales_digest test uses a counter to verify exactly one delivery on success and zero after exhaustion.

Pointers select values from the previous output, or the workflow input at entry. Use an empty pointer for the entire value. Only reference non-sensitive data in selectors and case constants since labels can appear in Studio. Decisions and successful outputs persist before advancing. Keep old graphs registered for pending releases. Publish placement edits as new configuration generations, and register structural changes in a new release.
