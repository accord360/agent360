# Design

## Context

At `0d0306b`, `packages/macros/src/lib.rs` generates registration helpers and `packages/sdk/src/{binding,sequence}.rs` already support typed calls and sequences. `project/registry.rs` currently takes a graph directly. `project/resources.rs` queues a factory with build-scoped bindings and records its uses. In GTM, identical application concepts have different authoring paths. The public guide and starter must converge with the runnable example. See [proposal](proposal.md).

**Status:** proposed public Rust syntax below. The before excerpts refer to the baseline. The after excerpts show the intended API, omit imports and unrelated selections, and are not claims of compiling code today. The release must ship complete tested counterparts.

## Goals / Non-Goals

One author should be able to follow a definition to its selection, call, test, source review and observed result. Make the short path explicit about security, effects and ownership. Keep typed builders for programmatic projects. Exclude a second registry, a low-code graph language, automatic service acquisition, new provider integrations, automatic deployment and an unrelated engine rewrite.

## Decisions

### 1. Name domain objects and separate the layers

The table gives the primary public spelling for new code and Studio wording. The left-hand side describes current entry points or labels where present. These names do not rename wire keys, SQL types, event IDs or historical rows. Capitalization in Rust follows its acronym conventions. A definition owns one name, a placement may have its own path and description, and a runtime handle represents authorized use. A kind-specific selector is never an ambient grant. The only association syntax permitted in `project.rs` is one named trigger → workflow pair per reviewed route. The SDK derives the existing TriggeredWorkflow binding and both directions of discovery. No additional binding files or project objects.

| Current Rust or GTM input | Proposed public declaration and selection | Studio wording | Boundary and migration |
| --- | --- | --- | --- |
| `Project`, `ProjectBuilder`, `project!`, `register!` | retain `Project`, `project!` and builder | Project Settings | Keep Project where it means the project. Forward existing explicit selection helpers during transition. |
| `ProjectAgent`, `AgentOptions`, `AgentRegistration`, runtime `Agent` | `#[agent]` → `LlmAgent`, `agent` | Agents / LLM agent | Distinguish model-driven definition from runtime Agent and standalone AgentBuilder. Convert old options explicitly. |
| `Model`, GTM `Models` and `model(...)` | `#[model_profile]` → `ModelProfile`, `model_profile` | Model profiles | A profile has effective settings and stable identity. Preserve direct Model as a lower-level provider binding. |
| `ProjectMemory` | `#[memory]` → `AgentMemory`, `memory` | Agent memory / History / Long-term memory | Reuse existing policy semantics. Avoid collision with the backing memory store. |
| `ProjectStorage`, `StoragePlan`, `registered_storage` | `#[storage]` → `ApplicationStorage`, `storage` | Application storage | Combine logical roles and validated factory in one definition. Keep live StorageServices separate. |
| `ProjectTable<T>` | `#[data_table]` → `DataTable<T>`, `data_table` | Data tables | Keep typed TableHandle and relation checks. |
| `RuntimeWorkspace` | `#[workspace]` → `AgentWorkspace`, `workspace` | Workspaces | Distinguish from catalog Workspace (tenant scope) and isolation::Workspace (backend). |
| `SandboxPolicy`, `SandboxHandle`, `isolation::Sandbox` | `#[sandbox]` → `Sandbox`, `sandbox` | Sandbox | Network access, timeout and resource bounds are settings on Sandbox. Keep the runtime handle and executor internal to the binding. Retire the previous declaration name without an alias. |
| `(String, ChatSurface)`, `surface` | `#[channel]` → `AgentChannel`, `channel` | Channels | Preserve surface keys and kinds. Avoid transport Channel and session Channel collisions. |
| `ProjectTrigger`, `Trigger`, `TriggerPreset`, `triggers` | `#[trigger]` → `WorkflowTrigger`, `trigger` | Triggers | Select the SDK user message, user action, webhook or cron type and configure it at the owner. A trigger alone has no workflow destination. |
| `TriggeredWorkflow` | `triggered_workflow(name => workflow)` | Triggered Workflows | Link one already selected configured trigger to one selected workflow. Preserve route identity and policy. |
| `NotificationRoute` plus `NotificationWebhook` | `#[notification]` → `NotificationRoute`, `notification` | Notifications | Keep recipient intent separate from runtime Notification and incoming trigger. The declaration names the selected trigger and channel and owns the audience policy. |
| `ReplyPolicy`, `channels/replies.rs` | retain `ReplyPolicy` under `AgentChannel` | Reply policy | Preserve origin rules independently of the Reply operation. |
| `ModelProcessor`, `Processor`, continuation resource | `#[processor]` → `AgentProcessor`, `processor` | Processors / Verified follow-up | Adapt the relevant typed hook. Preserve existing Processor trait and ModelProcessor backend. Follow-up is agent behavior. |
| `Function<I,O>` and `bound_function` | `Function<I,O>`, `function` | Function in the caller | Keep an independent function when it has a use. It is optional for tools and steps. |
| `#[tool]`, `Tool` trait, tuple registration | `#[tool]` → `authoring::Tool<I, O>`, `tool` | Tool | One reusable Tool for agents and workflows. Use `agent360_sdk::Tool` only for the qualified runtime trait. |
| `step`, `named_step`, `step_body`, `TypedStep`, `StepDefinition` | `#[step]` → `WorkflowStep<I,O>`, `step` | Steps | One author name. Keep TypedStep for an actual placement. Resolve prior schema keys internally. |
| `Graph`, `WorkflowBuilder`, `workflow`, `resource_workflow` | `#[workflow]` → `Workflow<I,O>`, `workflow` | Workflows | Graph remains compiled output. No separate resource workflow kind. |
| `Callable<I,O>`, `ProjectBindings` | `Callable<I,O>`, `Bindings` for advanced resolution | Use as tool / Use as step | Keep typed call mappings. SDK supplies the scoped resolver. |
| `Skill`, `ConnectedApp` | retain typed values, `skill`, `connected_app` | Skills / Connected Apps | Preserve explicit grants and app-specific operations. |
| `McpServerDefinition`, `agent360_sdk::McpServer` | `#[mcp_server]` → `authoring::McpServer`, `mcp_server` | MCP Server / MCP Servers | Qualify the runtime interface as `agent360_sdk::McpServer`. Preserve server-qualified operations and independent downstream grants. Retire the old declaration name. |
| `init_from_env`, `start_telemetry` | `#[observability]` → `Observability`, `observability` | Observability | One selected configuration owns sampling and safe signal settings. SDK owns lifecycle. |
| `ProjectSource`, `ProjectResource`, `SourceWriter` | derived source location, derived settings and reviewed route pair spans | Project source / Diagnostic catalog | Keep trusted extension metadata available to custom authors. Eliminate raw metadata records from ordinary projects. |

Use `agent360_sdk::authoring` for the new surface and selective prelude exports. Check root, prelude, attribute and downstream import collisions before stabilizing. Import `agent360_sdk::authoring::Tool` in author code. Execution adapters use the fully qualified trait and keep core metadata internal. Only identical representations may use temporary re-exports. Use checked conversions for changed contracts and keep stable builder escapes. See migration gates below.

### 2. One selection per item

Use the existing optional attributes in value-returning or executable form as appropriate. A named executable remains a normal directly callable function. A named resource returns a typed definition. The macro emits a descriptor alongside it, including the verified project-relative definition site. For the project macro, passing a named declaration path selects its descriptor by kind. Imported Rust paths can shorten names. Code generation must handle renamed imports, visibility, constants, generics and collisions with focused diagnostics. Existing handler attributes still work through the transition. Avoid registration through directory scans or link-time side effects, which obscure what a build enables.

**Before** in `apps/examples/gtm-agents/src/agent360_src/project.rs`, abridged

```rust
memory(memory::gtm_memory::memory()) @ memory::gtm_memory;
named_step("generate-response", "Generate Response") @ steps::generate_response;
step("internal-draft") @ steps::internal_draft;
resource_workflow(move |p| workflows::gtm_flow::workflow(approval, p.reply()?)) @ workflows::gtm_flow;
resource_workflow(|p| workflows::hr_flow::workflow(p.reply()?)) @ workflows::hr_flow;
workflow(workflows::lead_intake::workflow(approval)) @ workflows::lead_intake;
// Outside the macro, only when reporting is enabled
project.resource_workflow(move |b| workflows::lead_qualification_report::bound_workflow(b, resources), source)
```

**After** with named exports imported at the top of `project.rs`

```rust
project! { APPLICATION_KEY;
    // Selected SDK operations
    step(builtins::CALL_AGENT);
    step(builtins::REPLY);
    step(builtins::NOTIFY_GROUP);
    step(builtins::CONDITIONAL);
    step(builtins::PARALLEL);
    step(builtins::COLLECT);
    step(builtins::FOR_EACH);
    step(builtins::ITERATE);

    trigger(builtins::CRON);
    trigger(builtins::USER_MESSAGE);
    trigger(builtins::USER_ACTION);
    trigger(builtins::WEBHOOK);

    // Independent project exports
    model_profile(gtm_model);
    model_profile(flash_35);
    model_profile(flash_36);
    model_profile(hr_model);
    storage(primary_storage);
    observability(gtm_signals);
    memory(gtm_memory);
    memory(hr_memory);
    channel(web);
    channel(slack);
    processor(lead_qualification);
    tool(qualify_lead);
    step(internal_draft);
    agent(gtm);
    agent(hr);
    workflow(gtm_flow);
    workflow(hr_flow);
    workflow(lead_intake);
    workflow(demo_follow_up);
    workflow(batch_follow_up);
    workflow(lead_audit);
    workflow(capacity_plan);
    workflow(discount_review);
    data_table(leads);
    data_table(lead_qualifications);
    workspace(lead_reports);
    sandbox(report_builder);
    workflow(lead_qualification_report);

    trigger(daily_capacity);
    trigger(gtm_webhook);
    trigger(lead_import);
    trigger(discount_request);
    trigger(notification_test);
    notification(slack_notifications);

    // Associate already selected endpoints.
    triggered_workflow(daily_capacity => capacity_plan);
    triggered_workflow(gtm_webhook => gtm_flow);
    triggered_workflow(lead_import => lead_audit);
    triggered_workflow(discount_request => discount_review);
}.build()
```

Each identifier is an imported named descriptor. The macro expression is the complete proposed GTM inventory including optional declarations. The outer function only returns the compiled declaration. The project key remains `gtm-agents-demo`. Declare the report disabled in its own definition. Its dependencies are explicit named selections with no operational authority while inactive. The two Flash alternatives are reviewed profile names with eligibility restricted by the chosen mode. Offline providers are injected by the host as approved profile bindings. The shared defaults, prompt files, policy functions, fixtures and derived metadata are inputs to the named components, never a second inventory. Every consumer selects its references by stable kind and name. No other relationships, arguments, settings overrides, route tables, generic registrations, fallback handlers or closures belong here. Explicit builders consume each declaration's typed descriptor (for example `Project::builder(id, source).workflow(gtm_flow::definition(), owner)`). Accept the previous Graph argument via conversion where possible. Rust has no arity overloading. Retain previous signatures through their published paths during migration and put incompatible shapes in the new authoring module. Both forms lower once to the same validated project.

1. Collect named descriptors and conditional selection flags. Validate duplicate (kind, key), reserved origins, profiles, schemas and owner paths. Gates apply before deferred lookups. Inactive sources get a reason only.
2. For every `workflow` selection, normalize ready graphs and typed construction functions to the same deferred plan. Resolve only declared references after collecting selections, using project-bound handles. The SDK tracks actual lookups, verifies kind, project, row type and policy, and records dependencies exactly once. Composition uses no global application or ambient handles. Reject missing references, invalid cycles and incompatible contracts before opening stores or starting listeners. No factory runs on Studio discovery.
3. Supply runtime adapters only after validation. Keep deterministic declaration inputs separate from host credentials, provisioning, model clients and live renderer handles. Resolve per-run uses through the pinned context and retain path, actor, limits and trace lineage. Prevent a changed release or sibling placement from supplying a grant. Builder and macro projects produce the same graph, diagnostic metadata and effective rights.
4. Generate the public index from the verified build. Derive owners relative to `src/agent360_src/` and validate paths against symlinks, missing inputs and foreign roots. Keep an explicit source annotation for unusual generated modules. Raw SDK-generated files and unchecked paths never become writable.

### 3. Author behavior directly

Today `agents/gtm.rs` exports `agent() -> ProjectAgent` plus `#[agent] fn gtm(String, &AgentContext)`. `project.rs` applies an extra configure closure. The handler tests a workflow name, a step suffix, a disabled tool and a missing conversation before parsing JSON. Replace those decisions with one declaration and a typed input from the approved intake binding.

```rust
#[agent(name = GTM)]
fn gtm() -> LlmAgent {
    LlmAgent::new("GTM Bot")
        .instructions(include_str!("prompts/gtm.md"))
        .model_profile(GTM_MODEL).limits(agent_limits::gtm)
        .memory("gtm-memory").channels([WEB, SLACK])
        .tool(QUALIFY_LEAD).processor("lead-qualification")
        .on_message(GTM_FLOW)
        .handle(|input: GtmRequest, ctx| match input {
            GtmRequest::Review(verified) => review(verified, ctx),
            GtmRequest::Message(text) => verified_follow_up::respond_or_complete(text, ctx),
        })
}

#[agent(name = HR)]
fn hr() -> LlmAgent {
    LlmAgent::new("HR").instructions(include_str!("prompts/hr.md"))
        .model_profile(HR_MODEL).limits(agent_limits::hr)
        .memory("hr-memory").channels([WEB]).on_message(HR_FLOW)
}
```

`Review` takes a sealed `Verified<Qualification>` capability issued only by the validated intake edge. No public constructor or wire deserializer. Persist a reference to the recorded result, digest, operation, producer version, approved consumer path and scoped subject, never an authorization token. Revalidate on resume against the pinned lineage, scope and current permissions. Keep qualification disabled on the review binding. Untrusted chat can only construct Message. Keep verified follow-up in project logic, scoped to the same authorized conversation. The lead qualification guard stays a selected optional model processor with typed stage, order, denial and telemetry. It cannot turn assistant text into confirmed user facts. Preserve cancellation, limits, explicit test-model permission and model access for each agent. HR uses the default handler.

Today `tools/qualify_lead.rs` is annotated but selected as `Function::new("assess-lead", ..., tools::qualify_lead)`, called by a one-node workflow and re-exposed under `qualify_lead`. Preserve the annotated function and its unit tests. Select only `tool(qualify_lead)`. In intake use the same tool in a different role.

```rust
let selected: agent360_sdk::authoring::Tool<LeadInput, Qualification> = qualify_lead::definition();
let assess = Callable::<LeadInput, Qualification>::tool(QUALIFY_LEAD)
    .as_step("qualify-lead", Effect::Pure);
let preview = Callable::<String, String>::step("internal-draft")
    .as_tool("preview_draft", "Format an internal draft");
```

These use existing callable concepts. The reverse example is a fixture only. Exposing it requires explicit selection, per-agent grants, description and review under its own placement. A mapping can narrow access, never make a side effect pure. Pure applies to local calculation only. Validate target cycles after alias resolution. Preserve references to the previous qualification workflow in history. Multi-stage workflows such as Demo Follow Up remain independently reusable.

Replace `Node → StepDefinition → TypedIsolatedStep → IsolatedStep → Value` plus `Transition::End` with a function. The workflow decides where it ends.

```rust
#[step(name = "internal-draft", isolated_test)]
fn internal_draft(body: String) -> Result<String> {
    if body.trim().is_empty() || body.len() > 8192 {
        return Err(Error("expected nonempty draft text".into()));
    }
    Ok(format!("Internal draft · {body}"))
}

#[test]
fn draft_boundary() {
    assert!(internal_draft(" ".into()).is_err());
    assert!(internal_draft("é".repeat(4096)).is_ok());
    assert!(internal_draft("é".repeat(4097)).is_err());
}
```

Use one definition name and separate placement paths. Old durable schema labels and `answer` mappings are migration data. Isolated tests opt in explicitly and cannot authorize production effects. Local workflow transformations can be typed private functions. Reusable bodies are named selections. No requirement to publish a local validation function as a second workflow.

### 4. Organize the example around source owners

Target tree under `apps/examples/gtm-agents/src`. The starter uses only the components it actually selects.

```text
main.rs                     one SDK launch invocation
agent360_src/
  project.rs                selected names plus the four inline pairs
  agents/                   gtm.rs, hr.rs, prompts/
  model_profiles/           defaults.rs, gtm_model.rs, hr_model.rs, flash_35.rs, flash_36.rs
  memory/                   gtm_memory.rs, hr_memory.rs
  storage/                  primary.rs
  observability/            gtm_signals.rs
  tables/                   leads.rs, lead_qualifications.rs
  workspaces/               lead_reports.rs
  sandboxes/                report_builder.rs
  tools/                    qualify_lead.rs
  steps/                    internal_draft.rs
  workflows/                gtm_flow.rs, hr_flow.rs, lead_intake.rs, demo_follow_up.rs,
                            batch_follow_up.rs, capacity_plan.rs, lead_audit.rs,
                            discount_review.rs, lead_qualification_report.rs
  channels/                 web.rs, slack.rs
  triggers/                 daily_capacity.rs, gtm_webhook.rs, lead_import.rs,
                            discount_request.rs, notification_test.rs
  notifications/            slack.rs
  processors/               lead_qualification.rs
  settings/                 shared validated defaults and reviewed input files
  fixtures/                 only referenced offline providers and synthetic cases
```

Keep the verified follow-up handler with the GTM agent (private helpers may stay in a supporting module outside agents). Preserve prompts, evidence boundaries and diagnostics. Move reusable guard hooks into processors only when explicitly selected. No file in agents other than prompts and agent exports. Agent selection never implicitly picks a profile, ordinary tool or Slack installation.

**Named resources** replace `table()`, `storage()`, `memory()` and separate hand-registered plans. The annotation supplies the sole stable key. The author retains the row schemas, relation predicate, storage roles and policy.

```rust
#[data_table(name = "leads")]
fn leads() -> DataTable<Lead> { DataTable::new() }

#[data_table(name = "lead_qualifications")]
fn lead_qualifications() -> DataTable<Assessment> {
    DataTable::new().belongs_to::<Lead>("leads")
}

#[storage(name = "primary")]
fn primary_storage() -> ApplicationStorage {
    ApplicationStorage::new()
        .roles([Runs, Conversations, Memory, Slack])
        .adapters([Fixture, Sqlite, Postgres, Supplied])
        .when_required([Tables, Artifacts], Durable)
        .artifact_retention_seconds(900)
}

#[memory(name = "gtm-memory")]
fn gtm_memory() -> AgentMemory {
    AgentMemory::new("primary")
        .short_term(ShortTerm::history(8).thread_scoped())
        .long_term(LongTerm::off())
}

#[memory(name = "hr-memory")]
fn hr_memory() -> AgentMemory {
    AgentMemory::new("primary")
        .short_term(ShortTerm::history(8))
        .long_term(LongTerm::off())
}

// Illustrative replacement for LongTerm::off() in an authorized project only.
fn approved_knowledge() -> LongTerm {
    LongTerm::facts::<ApprovedFact>()
        .scope(Scope::project_user_agent_thread())
        .read(true).write_after_reply(false)
        .retention_days(30).max_entries(50)
}
```

`primary_storage` builds the validated store plan and typed factory, including approved fixture construction. SDK binds a supplied or resolved backend once. No hidden fallback from a required durable store to memory. Host selection, connection pools and credentials stay private. Retain HR's history of eight messages under its own existing scope. A durable conversation transcript is distinct from long-term memory. Working facts require a validated schema and retention. Semantic retrieval additionally requires compatible embeddings and an index. Explicit long-term policy must independently specify read, write-after-reply, expiry, retrieval and entry limits. Intersect with tenant, project, caller, agent, conversation rules, revocation and deletion at access. Ordinary GTM and HR calls do not write facts or invoke embeddings.

Use the same named factories for `lead_reports() -> AgentWorkspace` and `report_builder() -> Sandbox`. Report declarations request typed tables, scoped workspace and sandbox by name. Move schema provisioning out of `bound_workflow` into reviewed activation. Preserve `Related<Lead>`, operation IDs, single evaluation, durable receipts and authorization on both tables. Only `lead-qualification-report/render-report` receives a render capability. Keep `json-pretty-v1`, no network, 512/1024 byte input/output bounds, 1000 ms timeout, 900 s TTL, ownership and revocation checks. Explicitly verify disabled, mock and isolated real renderer paths with synthetic data.

**Memory-provided tools.** The only exception to individual tool selection is a memory explicitly chosen in the project, referenced by the agent and configured for long-term operations. `approved_knowledge()` above supplies Recall only. With `.read(false).write_after_reply(true)` it supplies Store only. Enabling both supplies both, while GTM and HR get neither by default. Never select these derived uses again in `project.rs`. A manually supplied same-name tool or duplicate binding fails with its owning path. Check eligibility during compilation and intersect with live subject, scope, resource, operation and placement rights at discovery and again before execution. Studio and project inspection distinguish conditional availability from effective authority and show the owning AgentMemory and agent path. Never expose another user's grants or facts. Validate typed facts and limits. Stage Store until successful completion, recheck policy and commit once using a scoped run, placement and tool-call key. A cancelled or failed reply cannot persist a new fact. Expiry, deletion or revocation prevent access and retries cannot resurrect data.

**Profiles** depend on [add-named-model-profiles](../2026-12-27-add-named-model-profiles/design.md). Its illustrative `models::gemini_flash` spelling can lower through the existing binding internally. Expose `model_profiles/defaults.rs` for shared options and independently named exports for `gtm-model`, `hr-model` and reviewed alternatives. Keep default Gemini 3.1 Flash-Lite, default-only Minimal thinking, 1024 output tokens, environment override behavior, 3.5 Flash-Lite and 3.6 Flash choices, separate fixture/gtm and fixture/hr. Respect compatible evidence and per-agent allowlists. Effective calls use the tightest approved limit including live 4 or fixture 8 ceiling. No implicit capability or test permission from a profile. The profile proposal owns evidence, eligibility UI, pinning and migrations. This proposal owns naming, exports and GTM consumption.

### 5. Put routing in one place

`triggered_workflow(daily_capacity => capacity_plan)` connects two previously selected endpoints. The named trigger must itself reference one selected SDK type. Resolve the Rust symbols to stable IDs, never guess by string conversion. Singular `trigger(notification_test)` selects the separately named opt-in webhook consumed by the notification route. It is not a fifth workflow pair. Inbound Web and Slack bindings remain agent and channel concerns. Existing triggered workflow identities and per-route subject configuration are preserved. No separate binding directory, second registration object, reverse map or editable destinations file.

```rust
#[trigger(name = "daily-capacity")]
fn daily_capacity() -> WorkflowTrigger {
    builtins::CRON.schedule("0 0 9 * * *").timezone(reviewed_zone())
}

#[trigger(name = "gtm-webhook")]
fn gtm_webhook() -> WorkflowTrigger {
    builtins::WEBHOOK.verify(gtm_request_policy())
}

#[channel(name = SLACK)]
fn slack() -> AgentChannel {
    AgentChannel::slack().replies(private_slack)
}

#[notification(name = "slack-notifications")]
fn slack_notifications() -> NotificationRoute {
    NotificationRoute::new(GTM, SLACK)
        .trigger("notification-test").allow_sender(DEMO_OWNER).limit(16)
}
```

SDK trigger types supply mechanics. Slack's normal incoming event requires the selected `builtins::USER_MESSAGE`. Slack-specific settings stay on the channel. A selected `builtins::USER_ACTION` enables no interaction by itself. Daily Capacity configures `builtins::CRON` with its reviewed schedule. Each of the distinct GTM webhook, lead import, discount request and notification test declarations references the same selected `builtins::WEBHOOK` with independent verification, filter and sender rules. A missing or mismatched SDK type is an error even when the file exists. A configured trigger contains no workflow target. A Triggered Workflow alone connects it to a workflow. Reject a workflow pair passed to the standalone `trigger` selector. Customize it on the channel with `.event(custom_event)`. GTM references Slack directly. Derive the existing typed trigger metadata and per-agent usage edges during validation. No separate Slack-specific event selection is needed. Reject incompatible channel kinds or duplicate event identities. Inbound metadata confers no installation, listener, authorization, Reply or delivery rights.

Preserve current schedule semantics when no explicit zone exists. Trigger settings own predicates, verification and reviewed route policy, including original target discriminator, identity and authorized account choices. The pair alone identifies its destination. Verify these exact migrations from `triggers/routes.json`.

| Trigger ID | Selected workflow ID |
| --- | --- |
| daily-capacity | capacity-plan |
| gtm-webhook | gtm-flow |
| lead-import | lead-audit |
| discount-request | discount-review |

Reject missing or unselected endpoints, wrong kind, conflicting keys, ambiguous active matches, duplicate pairs, unsupported inputs or grants. Several triggers can reference one workflow. Derive one versioned relation per association in both directions. Existing SDK dispatch identities remain scoped by trigger and target. Project validation cannot install listeners, generate tokens or grant ingress. A verified host must arm the approved route. Keep signature, replay, private origin and sender checks at ingress even if a caller forges matching input.

Studio Where used on either endpoint reads the same authorized relation and opens its single edit location. A destination edit changes only the typed pair span in `project.rs`. A cron, filter or security change edits the trigger owner. Use a constrained Rust token edit with expected source digest and validated declaration shape. Preserve comments, formatting outside the span and unrelated changes. Unknown syntax, expired grants, duplicate owners, changed bases or incompatible wiring prevent the write. Creation, rename and retirement update the relevant owner, imports/module wiring, references, pair and generated index in one reviewed patch or none. Rebuild independently before activation. Reject direct database publication for linked projects. Preserve the previous Git-source writer and repository role checks, including prompt-only access.

### 6. Put flow control in workflows

Today both chats wrap `TypedStep::agent_key("generate-response", agent, Effect::Pure)`. Replace the wrapper with one selected SDK capability. Preserve `step-definition/generate-response`, `main/1:generate-response` and the prior schema name as internal versioned mappings. The public label is Call Agent. Chat input validation remains a local typed function. Direct generation and webhook paths share validation and generation and deliberately omit delivery.

```rust
#[workflow(name = GTM_FLOW)]
fn gtm_flow(ctx: &Bindings) -> Result<Workflow<String, Reply>> {
    Workflow::new()
        .then(validate_gtm_message)
        .then(ctx.call_agent::<String, String>(GTM)?
            .review_if(gtm_approval_required(), DEMO_OWNER))
        .then(ctx.reply()?.text("reply"))
        .max_steps(8)
        .build()
}
```

The compiled Call Agent placement defaults to reconciliation for uncertain external effects. Refuse `Pure` for a model-capable use. Require transport evidence before allowing idempotent retry. Preserve release, model profile, typed request/result, allowed tools, approval subject, command receipt, step path and consumed budget. Retry verified pre-send failures only within limits. Reuse recorded completion after interruption. Reconcile ambiguous provider acceptance before any further dispatch. Replies have independent receipts. No raw provider error, history or secret in diagnostics.

**Workflow controls.** Each operation is explicitly selected above. The SDK supplies typed placements. The workflow supplies topology, local functions and limits. Check the selected operation at build time even when a branch would be skipped.

```rust
// Lead Intake, one outcome for a given assessment.
let next = ctx.conditional("qualified", |q: &Qualification| q.qualified)?
    .when_true(prepare_brief).otherwise(nurture);

// Demo Follow Up, two named paths and a typed join.
let parts = ctx.parallel("sales-context")?
    .branch("Agenda", demo_agenda).branch("Discovery", discovery_questions);
let draft = parts.then(ctx.collect("assemble", |ordered: Vec<String>| {
    Ok(ordered.join("\\n"))
})?);

// Lead Audit, one result per input, indexed errors retained.
let audit = ctx.for_each("audit", audit_row)?
    .max_items(64).concurrency(3).collect_errors();

// Capacity Plan, a bounded repeat with an explicit stop predicate.
let days = ctx.iterate("estimate-day", estimate_next_day)?
    .while_true(|plan: &Plan| plan.next_day <= 5).max_iterations(5);
```

A Conditional runs exactly one path with compatible output. Parallel schedules independent paths under a shared budget. Collect validates all required results and assembles them in declared order regardless of completion order. For Each maps a bounded input list by stable index with fail-fast or collected errors. Iterate evaluates the predicate before the first and every subsequent pass, including the final check. A false initial predicate returns the seed. A still-true predicate at the bound fails explicitly. Keep capacity's days 1–5, total 18, original placement identities and prior pinned range plans. Persist decisions, per-branch and per-index completion, loop position and receipts. Reject zero concurrency, missing join inputs, invalid limits and type mismatches. Cancellation stops new admissions, reconciles uncertain effects and never repeats finished work after recovery.

Extend existing typed builders for local map, named conditional, parallel join, list/range iteration, nested use, review and finish. SDK owns lowering to Graph, typed validation, deterministic branch order and input source selection. No generic default `Pure` for external actions. Preserve behavior against golden traces of all seven consumers of `steps/graph.rs`.

| Workflow | Behavior to retain |
| --- | --- |
| lead-intake | Root LeadInput, typed tool result, qualified branch through prepare-brief, approved sales-review and demo-plan, otherwise nurture then internal-draft. Preserve path IDs and eight-step budget. |
| demo-follow-up | Parallel Agenda and Discovery, deterministic assemble and the same terminal draft within eight steps. |
| batch-follow-up | Ordered child plans with parallelism three, collected errors, 66-step limit. |
| lead-audit | 1–64 input rows, validation errors in place, parallelism three and 66-step limit. |
| capacity-plan | Preserve range 1 through 5, total 18 slots and 66-step bound. |
| discount-review | Whole 0–100 percent, reviewer above ten, direct policy path otherwise, 66-step bound. |
| lead-qualification-report | Disabled by default. Explicit durable qualify-and-record then isolated render-report with eight-step bound. Resume after lost acknowledgement without duplicate rows or evaluation. |

Keep SDK Reply at the verified origin, Notify for one new private conversation and Notify Group for 2–16 individually keyed linked recipients. Only selected operations appear. The GTM demo uses explicit Notify Group and its named opt-in webhook. Reject the entire unauthorized batch before dispatch. Preserve text and A2UI, original subject, per-child keys, completed receipts, partial recovery and reconciliation. Group recipients never become actors. Delegate delivery and retries to the existing SDK machinery.


### 7. Replace hand-maintained source records

At the baseline, `project.rs:95–104` manually lists ten supporting resources. This ledger accounts for each. Keep the same effective permissions or narrow them. An authorized Rust editor cannot replace route approval, a JSON edit right cannot turn into arbitrary Rust access and a prompt-only role stays prompt-only. A migration requiring a new writer capability stays read-only until that capability is explicitly approved.

| Line and existing input | Canonical owner and generated evidence | Change and review |
| --- | --- | --- |
| 95 `defaults::limits()` | Agents reference typed `settings/agent-defaults.json` fields | Preserve validated 1–8 and ceilings. Derive JSON field owners and both consumer links. |
| 96 `defaults::settings()` | Typed Studio defaults at `settings/studio.json` | Keep the dedicated settings review and linked Git deployment path. No second defaults record. |
| 97 `routes::registrations()` | Named selected trigger definitions plus versioned retirement history | Migrate `triggers/trigger-sources.json` and its referenced inputs to typed trigger owners. Generate membership. Keep trigger-specific authorization and retirement evidence. |
| 98 `routes::destinations()` | Inline pairs in `project.rs` | Compare and retire `triggers/routes.json`. Require authorized, validated, span-limited route review. |
| 99 `registration/loader` | SDK trigger decoding and validation | Remove generic `triggers/routes.rs` and its Rust writer. Retain project-specific filters on triggers. |
| 100 `settings/loader` | Validated typed settings and SDK decoding | Replace `settings/defaults.rs` loader. Retain reviewed project rules at their true source. Remove the synthetic writer. |
| 101 `fixtures/inputs` | Agent test examples referencing synthetic inputs | Migrate `settings/inputs.rs` to referenced fixtures. Preserve authorized Rust review, test-only eligibility and redaction. |
| 102 `fixtures/models` | Deployment-injected offline provider fixture | Move referenced `models/offline.rs` into fixtures. Keep implementation read-only in Studio. Remove unused providers after consumer checks. |
| 103 `recovery/legacy` | Versioned run and migration evidence | `steps/legacy.rs` stays read-only during migration. Retire the file and active entry after the release gate. |
| 104 `registration/graph` | SDK graph lowering and each workflow's local transforms | Delete `steps/graph.rs` and its writer. Review project logic at the workflow. SDK internals are immutable through Studio. |

Generate `studio.bindings.json`, digests, usage edges and diagnostics through the same checked declaration paths. The index is evidence, never an editable registration authority. Reconcile `build.rs`, `packages/sdk/templates/src/`, release snapshots, writer path allowlists, source checks and Studio owner resolution together. Replace GTM's literal `fn agent() -> ProjectAgent` substring check with a typed export and ownership check. Fail on ambiguous keys, unselected component exports advertised as executable, symlink traversal, old duplicate inputs, collisions or forged metadata. An isolated project with no data tables, Git remote or sandbox uses the same SDK path.

### 8. One launch operation, two hosts

**Today.** `packages/application/src/startup.rs` exposes `RunnableApplication`, `ApiAdapter` and `CliAdapter`. `packages/adapters/src/bootstrap/mod.rs` already has a settings catalog, launch modes, role stores, identity and a private Studio socket. `packages/adapters/src/incoming/api/http.rs` provides an Axum router, `ApiConfig`, verifier interfaces, HTTP limits and `observe_request`. The standard SDK executable in `packages/sdk/src/bin/agent360.rs` handles source and project commands. The GTM executable separately repeats selection, module structure and startup. The current `project!` handles part of assembly. These are existing building blocks. The following facade and portable hooks are proposed.

```rust
// Today, abbreviated from GTM main.rs
mod application;
mod agent360_src { /* repeated module tree */ }
fn main() -> agent360_sdk::Result<()> {
    // Parse arguments and verify workspace, build and source commands here.
    agent360_sdk::observability::init_from_env()?;
    let _telemetry = agent360_sdk::observability::start_telemetry()?;
    application::launch(args, selected)
}
```

**Named observability.** `observability(gtm_signals)` selects this declaration. Neither a server hook nor a process-wide initializer is needed in project code.

```rust
#[observability(name = "gtm-signals")]
fn gtm_signals() -> Observability {
    Observability::new().enabled(true)
        .logs(SafeJson).traces(Sample::Ratio(0.25)).metrics(Bounded)
        .redact(Redaction::Strict).export_if_bound("private-otlp")
        .queue_capacity(1024).flush_timeout_ms(1500)
}
```

Reject duplicate selections, invalid sampling, unbounded settings and raw secrets. The deployment supplies the optional private endpoint and credentials, may narrow collection and cannot weaken mandatory redaction. A disabled configuration does not create exporters. In both hosts the SDK owns initialization, correlation and bounded shutdown of its pipeline, leaving a supplied subscriber intact. Propagate trusted context across agent, workflow, tool and nested calls. Keep root identity on retries and resume with distinct attempt spans linked to the saved operation without replaying prior signals. Provide scoped Studio run details and aggregate measures without exposing payloads or credential material. Unselected or disabled tracing produces no fabricated evidence.

**Default path.** The starter supplies this entire `src/main.rs`. After authoring `src/agent360_src/project.rs` use `cargo run -- start-api` in the project. Existing package-qualified and Compose entry points keep their arguments. This is a proposed single macro invocation, with no separate server CLI installation or Studio process in the binary.

```rust
agent360_sdk::launch!();
```

The SDK starter supplies a standard build hook invoking the SDK build helper for Cargo dependency tracking, module declarations and evidence. Compile the conventional project module and declared imports through a generated module tree in `OUT_DIR`. Derive module paths from explicit named imports and standard project-relative source paths. Require an explicit Rust module for an unconventional helper and reject ambiguous globs or dynamic owner inference. Generate deterministic path dependencies for templates, add/remove/rename, conditional files, prompts and policy inputs. A filesystem digest walk may detect changes. It cannot register or execute components. Resolve the project constructor exactly once per launch, without loading providers for inspection. Check single-file changes in incremental Cargo builds and clean builds. A private draft, generated metadata or unreferenced source file cannot enable a feature.

**Optional embedding.** An existing service can use the same generated project constructor. `compiled_project!` yields the same verified declaration inputs without generating `main`. Host-specific choices stay in the embedding service. The default GTM example needs none of this.

```rust
async fn mount(host: MyAdapter, verifier: TrustedVerifier) -> Result<()> {
    let settings = ServerSettings::local()
        .prefix("/agent360")
        .max_body_bytes(64 * 1024)
        .authenticate(verifier)
        .middleware(ValidateLocale)
        .route(Route::post::<Estimate, Quote>("/quote", quote).require("quotes.read"));
    Launcher::new(agent360_sdk::compiled_project!())
        .server(settings)
        .use_host_subscriber()
        .serve_with(host).await
}
```

`ValidateLocale` accepts allowlisted locale values into a typed request extension and can reject invalid input before calling the handler. Its completion callback records only a bounded outcome. `quote` receives verified scope and typed `Estimate`, returning a validated `Quote`. Test both successful and rejected calls. The host may supply a native transport and runtime. The SDK owns standard policy evaluation, built-in operations, safe request extensions and a normalized route manifest. Keep the lower-level startup APIs through the documented migration window.

| Current GTM responsibility | Component-owned inputs | SDK or host responsibility |
| --- | --- | --- |
| `main.rs` module declarations, constants, argument parsing, projects, `--project`, generate/check/inspect sources | Named exports, project ID and testable logic | SDK generates modules, dispatches commands and verifies workspace, revision, selected build digests and authorized canonical roots before writes. Preserve read-only inspection. |
| `build.rs` digest walk, Git evidence and trigger source list | Reviewed source files and named pairs | SDK build helper tracks inputs and produces deterministic evidence. Keep missing proof distinct from verified. Deployment checks the selected release before serving. |
| `application.rs::definition` mode, Gemini key, model, deadlines, approval, repository, renderer image, provisioning | Profiles, workflow review, typed settings constraints, report gate, storage roles and channel declarations | SDK derives a typed catalog with conditional requirements. Host supplies explicit modes, endpoints, secret references, signed identity policy, resource limits and deployment evidence. Never enumerate or print arbitrary environment values. |
| `configure_runtime`, `project(&Models::Fixture, false)` for storage, overlay and fixture data | Named storage factory, logical dependencies, authorized offline examples | Prepare one validated plan. Open and check each required role once, reuse supplied stores, release only owned resources, and reject missing durable capabilities. Provisioning requires separate approval. |
| `launch`, local environment helpers, Studio credentials and Slack setup | Channel modes, authorized origins, scoped policies | Preserve explicit shell precedence and existing local Studio-only ignored-file behavior. Retain private generated-token lifecycle, reject chat token reuse. Keep Compose admin on `/studio-ipc/admin.sock` and refuse sharing that standalone socket across workspace projects. Never arm live Slack, providers, external writers or reports from detection of a key. |
| `recovery`, previous graph constructors, retired versions and test demo | Current workflow behavior, declared history transformations and intentional demo use cases | Verify persisted work before activation, migrate or drain safely. Keep a fixture-only demo command with no real delivery. Port example-specific tests out of deleted modules. |
| `init_from_env`, telemetry guard, process lifetime | Named Observability settings | SDK manages the selected pipeline, cancellation, logging, optional exporters and bounded flush in either host. Custom hosts keep their existing subscriber. |

**Ordering and failure rules**

1. Normalize process settings, host capabilities, transport policy and selected workspace. Resolve verified build identity, duplicates and references. Preserve legacy CLI aliases only for their migration window. Inspection can run entirely offline. Development defaults are loopback, authorized fixture mode and external integrations disabled. Remote binds require deliberate authentication and transport policy.
2. Validate configured prefixes, allowed origins, limits, declared methods, route schemas, reserved namespaces and normalized collisions against built-ins and Studio. Require supported streaming, request limits, signature verification, cancellation, completion hooks and private administration for each enabled capability. Reject any missing requirement before binding or advertising readiness. Finish storage, recovery checks and required resources before accepting traffic. Unwind partial startup in reverse ownership order.
3. Establish a fresh bounded diagnostic context, overwrite untrusted internal propagation and bind the matched route. Authenticate using host-verified evidence, enforce operation and project policy, then run applicable typed hooks in order and validate input. Verify signed Slack bytes before any body change. User extensions can narrow access or return a rejection. They cannot choose a principal, modify grants, bypass authentication, obtain raw secrets or promote Studio test values into authority. Only approved typed values propagate into nested calls. Preserve pinned run identity and reauthorize a resume.
4. Validate output and finish entered layers in reverse order once on rejection, success, error, timeout, cancellation or disconnect. Streaming finish belongs to terminal completion or drop. Do not rewrite committed responses or promise forced interruption of arbitrary custom code. Observe failures before middleware separately. Distinguish run-progress streams from deferred provider-token streaming.
5. Extend `packages/adapters/src/observability.rs`, `observability/{otel,victoria}.rs` and `packages/core/src/telemetry/`. Typed options cover level/format, permitted sampling, bounded metrics, opt-in exporter references, queue and shutdown limits. Preserve operation naming, approved lineage, unsampled request counts and bounded duration histograms. No raw route parameters, identity labels, prompts, bodies or secrets. Validate bad configuration before readiness. On backend outage shed diagnostics and report bounded loss without changing business outcomes. Keep Studio run traces separate from Dashboard metrics, private and permission-scoped. No invented spans or zeroes.


### 9. Evidence from Mastra

This is a focused authoring and host comparison against [Mastra revision 00b3642f3f2b](https://github.com/mastra-ai/mastra/commit/00b3642f3f2bd4747db67cc3043f94a65738424d) and the linked official documentation, which may evolve separately. References point to implementation decisions and test cases reviewed as source. No Mastra suite ran here. The proposals describe Rust behavior to verify. They imply no parity for provider breadth, UI, licensing, storage engines, agent durability, or isolation backends.

| Area | Mastra evidence | Agent360 at `0d0306b` and proposed proof |
| --- | --- | --- |
| Selection and agents | The instance accepts named tools, processors, workflows and agents. Agent configuration holds instructions, tools and memory. [Agents](https://mastra.ai/docs/agents/overview) · [instance](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/index.ts#L2223-L2393) · [agent](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/agent/agent.ts#L1477-L1598) | `packages/sdk/src/project/registry.rs` and GTM macros already select definitions. Eliminate the split handler, descriptor and configuration closure. Test default HR, custom GTM and denied undeclared use. |
| Tool and step reuse | Factories adapt agents and schema-bearing tools to steps. [Workflows](https://mastra.ai/docs/workflows/overview) · [tool](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/tools/tool.ts#L839) · [tool fixture](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/tools/tool.test.ts#L20) · [factories](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/workflows/step-factories.ts#L40-L163) | `binding.rs` supports per-role calls. Replace qualification indirection and hand-translated graph bodies. Validate both reuse directions, one authorized decision, typed error and receipt behavior. |
| Memory and processors | A regression test checks parent memory restoration after failed nested execution. Static processor workflows have separate registration tests. [Memory](https://mastra.ai/docs/memory/overview) · [failure case](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/agent/__tests__/workflow-tool-memory-isolation.test.ts#L143-L200) · [processor tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/processor-workflow-registration.test.ts#L29-L58) | `memory/` and `processors/` already contain GTM policies. Keep processor selection explicit. Test history bounds, denied persistent writes, context cleanup on failure and no cross-thread follow-up. |
| Storage, workspace and sandbox | Storage domains, workspace attachment, shutdown and isolated execution have distinct responsibilities. [Storage](https://mastra.ai/reference/storage/overview) · [sandbox](https://mastra.ai/docs/sandbox/overview) · [workspace](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/index.ts#L2271-L2274) · [registration](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/workspace-registration.test.ts#L71) · [shutdown](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/shutdown-storage.test.ts#L8) | GTM `storage/primary.rs` and `workflows/lead_qualification_report.rs` handle roles and reporting. Bind once, verify ownership and close only owned stores. Only the authorized render step receives a sandbox. |
| Channels | Mastra tests route attachment during static channel construction. [Channel tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/channels-resolver.test.ts#L29-L43) | GTM `channels/`, `notifications/slack.rs` and `bootstrap/slack.rs` have distinct policies. Keep agent channel choices local and require explicit live activation and verified installation. Test zero sends on project construction. |
| Server configuration | The constructor normalizes custom route lists and tests cover updates. [Server](https://mastra.ai/docs/server/overview) · [configuration](https://mastra.ai/reference/configuration) · [normalization](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/index.ts#L165-L168) · [tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/set-server.test.ts#L38-L50) | `ApiConfig` and `HttpSettings` exist. Add one typed policy and normalized manifest across default and custom adapters. Reject protected-path overlap before activation. |
| Adapters and middleware | A supplied instance backs adapters. Initialization sets context, auth, scoping checks, hooks, HTTP logging, license and policy checks before custom and built-in routes. A base hook warns when Hono middleware cannot run. [Adapters](https://mastra.ai/docs/server/server-adapters) · [custom adapters](https://mastra.ai/docs/server/custom-adapters) · [middleware](https://mastra.ai/docs/server/middleware) · [initialization](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/server/src/server/server-adapter/index.ts#L1041-L1052) · [warning](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/server/src/server/server-adapter/index.ts#L1201-L1213) | `startup.rs` delegates transports. Agent360 needs checked capability negotiation and common lifecycle semantics. Reject missing mandatory protections. Exercise the same route suite over both adapters, without introducing a Mastra license dependency. |
| Request scope and auth | Custom routes can validate payloads and use middleware. API and Studio authentication can differ. [Custom routes](https://mastra.ai/docs/server/custom-api-routes) · [request context](https://mastra.ai/docs/server/request-context) · [auth](https://mastra.ai/docs/auth/overview) · [adapter tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/server/src/server/server-adapter/index.test.ts#L271-L466) | `http.rs` uses trusted verifiers and replaces the internal trace header. Keep private Studio isolation. Test extension forgery, early rejection and two concurrent identities on standard and custom routes. |
| Telemetry | Instance initialization handles absent observability. Tests cover exporter registration and optional HTTP logging. Metrics can derive from completed spans. [Overview](https://mastra.ai/docs/observability/overview) · [traces](https://mastra.ai/docs/observability/tracing/overview) · [metrics](https://mastra.ai/docs/observability/metrics/overview) · [initialization](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/index.ts#L2128-L2150) · [exporter tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/core/src/mastra/register-exporter.test.ts#L57) · [HTTP tests](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/server/src/server/server-adapter/http-logging.test.ts#L25-L49) | Existing Agent360 OpenTelemetry and Victoria paths remain. Offer typed host configuration, validate bad settings, count requests independently of sampled spans and verify redaction, bounded shutdown and exporter failure. |
| Local development, build and inspection | CLI development and production builds have separate bundling paths. Studio can inspect configured components. [CLI](https://mastra.ai/reference/cli/mastra) · [deployment](https://mastra.ai/docs/deployment/mastra-server) · [Studio](https://mastra.ai/docs/studio/overview) · [dev](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/cli/src/commands/dev/dev.ts#L451-L487) · [build](https://github.com/mastra-ai/mastra/blob/00b3642f3f2bd4747db67cc3043f94a65738424d/packages/cli/src/commands/build/build.ts#L95) | Use Cargo, the SDK launch macro and existing Compose Studio. Compile an independent package, test both hosts and verify reviewed source, active generation and authorized usage links after rebuild. Hot reload and a new deployer are out of scope. |

## Risks / Trade-offs

- Hidden registration undermines review. Generate repetitive wiring only for selected descriptors. Keep consumer choices searchable and typed, with source locations and builder parity. Prefer an explicit diagnostic to guessing names or masking a wrong role.
- Automatic conversion can accidentally broaden rights. Require the intersection of declaration, placement, subject, resource and host grants. Check effects before use and on resume. Review changes at the narrowest owner. In particular a new route must never inherit general-purpose source write privileges.
- Host variation can lose mandatory hooks, leak credentials or change shutdown semantics. Keep a common checked contract, an isolated integration fixture and native transport ownership. Reject configurations that cannot meet the contract.
- A shorter example can hide historical risks. Retire redundant code using the following evidence gates. Block cutover whenever a pending review, delivery or provider effect cannot be reconciled.

## Migration Plan

1. **Baseline and dependencies.** Freeze current public Rust imports, templates, Studio labels, release and source fixtures, behavior transcripts with synthetic inputs and persisted graph versions. Record current path, consumers, intended owner, conversion, evidence and removal version for each legacy item. Include `packages/sdk`, `packages/macros`, application, adapters, GTM, docs, examples, integration crates, downstream API commitments and migrations. Search and coverage results alone cannot establish that durable records are unused. Resolve profile contract changes with the linked proposal before merging profile-dependent work.
2. **Port supported consumers.** Add the canonical authoring surface, host and adapters with parity tests. Migrate the starter, GTM, docs and release fixtures in the same series. Retire unused private exports immediately after testing. The explicit Sandbox rename ships without an alias. Migrate its imports directly at the breaking boundary. For other supported signatures that differ, ship a documented transition release with deprecation diagnostics, checked conversions and a specified removal version in the next breaking SDK release. Run an old-import consumer against that transition and a migrated consumer against the final release. Do not keep a permanent alternate spelling.
3. **Classify durable work.** Inspect scoped counts by release and state across supported stores. Include pending approvals, retry checkpoints, operation attempts, trigger links, child paths, delivery and provider receipts, settings snapshots, source owners and active deployments. Account for the GTM v1–v3 recovery branches and current v4 pins, `steps/legacy.rs`, `answer`, `generate-response`, previous GTM/HR/intake graphs, `assess-lead`, `qualify-lead`, `notification-batch`, `notification-delivery`, older webhooks and every key in section 7. Distinguish historical evidence, resumable work, active references and genuinely unused code.
4. **Verify before changing state.** Back up the prior release and data. Dry-run a scoped, version-checked migration with per-version counts and blockers. Freeze dispatch for the affected scope. Port supported state transactionally or with resumable checkpoints using stable keys and repeat-safe writes. Preserve the original record, pinned code identity, payload schema, subject, reviewers, permissions, control point, child receipts and already-consumed effects. Store canonical evidence or an explicitly reviewed continuation mapping. A new implementation cannot silently take over an older run. Unconvertible work stays pinned to the original release for reconciliation or draining. Block incompatible activation or deletion and report affected IDs through authorized diagnostics.
5. **Prove deletion and rollback.** Compare dry-run and migrated counts. Interrupt and repeat. Resume pending approval and partial group fixtures exactly once. Reopen in-flight released graphs and verify historical Studio links. Restore the previous binary and consistent data from the verified backup in isolation, reconciling receipts before re-enabling dispatch. Never restore a stale effect ledger over newer sends. Remove old API paths at the declared boundary, old graph generators, loader files, retired JSON, dead fixtures, stale index entries and obsolete documentation after checks pass. Keep only necessary versioned data and tested migrations. Re-run a clean starter build and full release checks.

## Open Questions

No additional product decision blocks the plan. The implementing release must record the actual SDK removal version and a per-deployment migration report. Existing user databases have not been inspected by this planning change. The contracts and test gates above define how to handle unknown records.
