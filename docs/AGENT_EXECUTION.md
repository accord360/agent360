# Agent execution

## Attach tools and processors

Define handlers once and select them on the agent. A project imports supporting modules for compilation and registers the agent. Only explicit attachments grant access. Legacy project selections remain available.

```rust
LlmAgent::new("GTM Bot")
    .instructions(project_source!("agents/prompts/gtm.md"))
    .model_profile("flash-lite")
    .bind_memory(gtm_memory::definition()?)
    .tools([qualify_lead::attachment()])
    .processors([lead_qualification::attachment()?])
```

A typed tool can take a second argument of type `&Invocation`. Check control before effects. Keep credentials in host adapters. Tool input and output schemas describe only business data. Direct calls to the Rust handler do not authorize a model call.

## Generate and stream

On a built standalone agent, await `generate(text)` for a text result or `generate_object::<Report>(text)` for a schema-checked object. The result contains `object`, `model_calls` and `tool_calls`. Use a type deriving Deserialize and JsonSchema that fits the local schema subset. A project agent bound to an application exposes synchronous `generate` and `generate_object` through the existing request path.

Native typed output requires matching capability evidence. The Gemini Flash-Lite protocol test covers tool-free JSON responses against a loopback server. For a separate formatting stage use `generate_object_with::<Report>(TurnInput::new(text), formatter, limits)`. The SDK reserves one model call, removes tools and checks the result. Both calls share cancellation and the deadline. Set TurnLimits for model, tool and total call ceilings. Ordinary generation stops at the first final answer or an execution limit.

```rust
let mut stream = agent.stream("Summarize the review")?;
while let Some(fragment) = stream.next().await {
    // Render provisional text only.
    show(fragment);
}
let answer = stream.finish().await?;
```

Use `stream_object::<Report>` and choose `next()` for JSON text or `next_object()` for complete top-level fields in provisional snapshots. Call `finish()` for a validated final Rust object. Use `stream_object_with::<Report>` for a separate formatter. Only its deltas reach the reader. A provider with verified streaming can supply deltas. Final-only providers deliver one processed value. A local reader can cancel explicitly. Dropping it detaches. Hosted Web replies and durable workflow runs support reconnection. Local model deltas are transient.

## Guardrails

Use `.processor(guardrails::normalize())`, `.processor(guardrails::screen_injection())` and `.processor(guardrails::mask("sensitive-pattern")?)` on AgentBuilder. The screen is a heuristic for common instruction overrides. Maintain independent authorization for all effects. Use `with_processors` on a built agent to prepend checks to a single request without replacing agent checks. A denial stops processing. Invalid masks fail construction. Structured values containing a match are masked as a unit and subject to schema validation. An active processor chain buffers the model response through the output stage, including matches split across fragments.

## Pause for a human

Use `ToolPolicy::require_approval_when` for a host approval lookup on processed arguments. Use `ask_caller_when` for an additional interactive decision in a durable Call Agent step. For a question, create a tool with `authoring::Tool::asking("qualify", "Qualify a lead", "How many seats?", |lead: Lead, seats: u32, invocation| { ... })`. The answer is separate from model arguments. The handler starts after the answer and any required approval. A decline ends dispatch.

On a persistent host, read `RunHandle::tool_questions()` and submit `answer_tool(ToolAnswer { id, value, reason: None })`. The HTTP equivalents are GET and POST on `/v1/runs/{run}/tool-questions`. Use the returned ID and a JSON value matching the supplied schema. Approval uses a boolean and can include a short decline reason. Authority, current step and release are checked before a decision. Duplicate decisions fail. A failed transport after acceptance requires inspecting the run before retrying. Run `cargo test --locked -p agent360-gtm-agents --test review` for an offline example that uses the GTM qualification handler, reopens SQLite, supplies a seat count and approves the reviewed call. It also exercises cancellation and duplicate answers. See [review.rs](../apps/examples/gtm-agents/tests/review.rs).

## Follow an existing Web reply

Call `RunHandle::follow_output` or poll GET `/v1/runs/{run}/output`. Supply the previous JSON cursor in `x-agent360-output-cursor`. Set `x-agent360-follow: until-idle` for a long poll of up to ten seconds. Repeat with the returned cursor while active or while more pages remain. Workflow pages report step transitions and committed output. The pending list contains current question IDs. Fetch their details from the tool questions endpoint. The reader must own the run and retain origin and subscription permissions. The cursor is independent of graph events and transient activity. Replay covers up to the last 48 reply frames within 24 hours of creation, in pages of 16. On a gap inspect the run and continue from the returned cursor. The replay window limits access through this endpoint. The underlying store retains its ordinary records. Closing the reader leaves work running. Use the cancel endpoint to stop it.

## Code mode

Attach `CodeMode::new("execute", ["qualify_lead"], 8)?.attachment(project_source!("agents/gtm.rs"))` alongside the allowed tools. The interpreter accepts bounded JavaScript with JSON object arguments and an array return. It rejects imports, globals, loops, nested code tools and calls outside the selected subset.

```js
const a = await tools.qualify_lead({"company":"Example","seats":12,"monthly_budget_usd":400});
const b = a.qualified ? await tools.qualify_lead({"company":"Another","seats":10,"monthly_budget_usd":300}) : null;
return [a,b];
```

Conditions read a boolean or one boolean field from a previous result. Both the grant and the budget must cover the conditional call even when skipped. Programs are bounded to 16 KiB, 16 calls and 64 KiB of results. On durable Call Agent steps, the saved plan and per-call receipts let execution reuse completed calls on resume. Unresolved effects still require reconciliation.

For TypeScript, bind `WorkspaceRuntime::typescript` with an immutable local Node 24 image ID, private receipts and an approval callback. Use an isolated Docker sandbox with a tools-only view, command `typescript-v1`, up to 10 seconds and 16384 output bytes. Grant the command to the agent. Pass the borrowed sandbox to `CodeMode::typescript`, then pass the returned input to the selected code tool. The pinned worker strips type annotations in a read-only, network-disabled container. The same bounded interpreter handles both languages. There is no general JavaScript runtime or direct Node API available to programs.

Run the Docker conformance check with a reviewed local image.

```sh
AGENT360_TEST_NODE_IMAGE="$(docker image inspect node:24-slim --format '{{.Id}}')" cargo test --locked -p agent360-sdk --test mounted typed_program_in_pinned_workspace -- --ignored
```

## Resolve a request and recover safely

Use `definition()`, `metadata()`, `default_options()` and `list_tools()` on a built agent. Resolve a typed context to instructions and a previously approved model with `resolve`. Select a subset using `active_tools`. Both operations return a separate agent. Request context must come from an authenticated source.

`TurnHooks::prompt` receives the step number, the current text and a mutable JSON value private to that hook and turn. Its edits apply only to the outbound request before the model guard. `model_output` shapes the processed tool result for inference. Configure transcript redaction separately using ToolHistoryPolicy. A stop predicate can end a tool round with a guarded answer. Listeners receive phase, tool round and terminal usage events. Use `Tool::<Input, Output>::client` to request an authorized client result through the durable question protocol.

`ErrorProcessors::on` registers handlers by ID. The first matching handler decides recovery. `ProviderRepair::Fallback("backup")` requires a previously approved model ID on the same provider. A request override preserves the agent's memory handler. Use `max_retries(0)` to disable retries. The default cap is three, bounded further by remaining model and total calls. History and prefill repairs require explicit adapter classification. Automatic transient retries require a retryable transport or server classification. A visible prefix, cancellation, credential errors and quota exhaustion prohibit retries. The SDK never sends an error body to the model.

## Optional services

Configure `TurnHooks::response_cache(ttl, capacity)` for bounded in-process replay of accepted, tool-free text. Lookup includes caller, conversation, application, model and the processed request. Durable turns, shared messages, schema-constrained output and tool-bearing agents bypass the cache. Cached answers pass through output guards again.

`agent.services(&caller)` binds request-local voice and scoring adapters. Install a Voice implementation with `voice` to transcribe input and synthesize only accepted output. Attach evaluation scorers with `scorer` and inspect their revisions through `list_scorers`. No speech service or scorer is selected implicitly.

Use `application.suspended_runs(&caller, offset, limit)` to locate owned, resumable workflows. Fetch tool questions on their run handles before answering. The stored tool plan includes the model attempts spent on recovery so reopening a workflow cannot reset that charge.

Use `RunHandle::follow_work` to watch an authorized run until it pauses or finishes. Save the returned cursor and subscribe again after a human decision. Returning false from the callback detaches the reader. Notifications stay out of conversation memory.

A managed workspace exposes `workspace.list_skills()` and `workspace.get_skill(selector)` for discovery. Configure the runtime's `review_skills` callback before using `workspace.activate_skill(selector)`. Activation checks the selected skill against the review policy.

In `project! { ... }`, add `resumable_streams(false);` to disable new Web reply journals and output cursor reads, including workflow results and the follow APIs. Ordinary generation, authorized workflow checkpoints and conversation storage remain available. Disabling replay does not erase existing records. Re-enabling it makes retained history accessible to authorized callers again.

Configure `TurnHooks::ui_output` and `model_output` independently for a tool name. Each projection starts with its processed result and passes through tool-result guards. Listen for `TurnEvent::ToolView` after a successful turn. Route the view only to an authorized reader of the associated caller and run. The view includes the tool and call ID. Use those IDs for deduplication across durable retries.

Cancellation from another worker sets a persistent stop request. The owner checks at model and tool boundaries and before publishing reply frames. A blocking provider can continue until its transport returns. Late results are discarded.

## Select an agent for a request

Call `select_for(context, resolver)` with validated host context. Return an `AgentSelection` containing the instruction text, approved model ID, description, metadata and a subset of the agent's tools. A request can narrow access only. Inspect the returned agent with `description()`, `instructions()`, `model_id()`, `metadata()`, `memory_policy()`, `default_options()` and the list methods. The `generate_legacy` and `stream_legacy` entry points share the same guards and tool selection.

For a single routing decision, configure `LlmAgent::network(["sales", "support"])` on a dedicated router. Select each specialist in the project. The router uses its model to choose a target and the context to pass. Each specialist keeps its own model, tools and guards. Allocate at least two model calls, including the router call. A recorded choice is reused on recovery. Use a workflow with explicit review steps to coordinate parallel effects.

## Recover delegated work

An external scheduler can call `claim_delivery(id, caller)` for an existing queued or paused run on a persistent store with fenced revisions. The worker keeps its opaque claim locally. Pass it to `dispatch_claim` for execution or `decide_delivery` for an authorized review. A fresh claim invalidates earlier ones. A running effect cannot be taken over. Review, resume and inspection permissions still apply. Use `pending_reviews(root, caller)` to discover unresolved child reviews after restart. Declining a required child fails the fan-out without undoing an approved sibling.

After completion, reclaim the terminal checkpoint, read its result through `dispatch_claim` and call `acknowledge_delivery` with that claim. A duplicate delivery returns the saved result. A duplicate acknowledgment using a consumed claim fails. This interface is designed for an authenticated host adapter. It does not accept worker identity or revision numbers from a model.

## Preserve an interrupted private reply

For standalone text, `thread_stream(store, caller, application, thread, message, input)` reserves one identity on a durable store. Pass a verified caller and host-owned application and thread keys. Read chunks with `next().await?`. Call `cancel()` to store the already consumed prefix under that identity or `finish().await?` to store the accepted response. Use `thread_reply` with the same scope to read it. An interrupted reply is flagged and never enters automatic model context. Dropping a reader does not commit a partial reply. The reservation remains to prevent a duplicate request.

## Remote TypeScript frontends

A host can bind a trusted `RemoteWorker` through `RemoteTypescript::new` and `WorkspaceRuntime::remote_typescript` with the custom sandbox provider. Pin the worker revision and use private receipts. The worker must enforce a hard deadline, no network, no host files, no ambient credentials and a memory limit of at most 128 MiB. Its polling transport must be nonblocking. The SDK closes jobs on success, error, cancellation or timeout. The worker receives only source and job limits. Returned code is checked by the same restricted interpreter as local TypeScript. Tool execution and credentials stay with the host.

For connected programs, attach each selected tool to the agent and declare its ordinary service access. Use a durable Call Agent placement. The program digest scopes the nested call IDs. The broker validates the selected branch against live service assignments and tool policy before dispatch. A connection challenge or review can suspend execution. Recovery reuses prior receipts.
