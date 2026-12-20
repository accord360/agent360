# Design

## Context

Today Agent::new takes three arguments and Application::new takes a store.
The SDK reexports application, adapter and storage internals. AgentPolicy already
owns memory selection, while dispatch resolves the verified caller and history.
Direct invocation has no implicit conversation. Preserve these distinctions.

The HTTP adapter currently combines authenticated chat, events, webhooks,
run inspection, cancellation, child operations, Slack callbacks and metrics.
The CLI also exposes trusted local operations such as workflow execution and
approval. Different authorization boundaries are intentional.

## Goals / Non-Goals

Reduce the number of concepts needed to author, host and operate an application.
Make the Rust quickstart small enough for one prelude import and an async main.
Give simple and hosted agents identical model, tool and policy semantics.
Keep advanced APIs available. New model-token streaming, a new workflow engine, replacement
of the provider trait and removal of public exports are outside this change.

## Decisions

### Measure and reduce the default surface

Inventory every public crate export, documented setting, CLI verb and HTTP
method/path. Record its audience, canonical replacement, access requirements,
compatibility status and tests. Use one recommended form per operation. Keep
alternate forms out of the primary prelude, quickstarts and top-level help.
Report primary and total counts separately. Retaining aliases may increase
the total count. Require a smaller recommended surface and fewer setup steps
for prompt, tool, chat, workflow and host examples before accepting the change.

### Share semantics across adapters

Keep policy, ownership checks, idempotency and state transitions in application
services. HTTP and CLI translate their inputs into the same operations.
Normalize run IDs, conversation IDs, event IDs, statuses and child references
without conflating a message event with a workflow run. Share error classes
and operator-safe messages. Preserve provider details in protected diagnostics.
Use examples.md as the initial mapping and expand it to cover every existing
operation, including those supported on only one interface.

### Keep the existing crate and constructors

Use agent360_sdk::prelude with a curated set of builder, tool, model, memory
and result types. Offer AgentBuilder::new and ApplicationBuilder::new so
Rust callers can still use Agent::new and Application::new with their
existing signatures. Avoid introducing a second Agent type under the same name.
Keep transports and detailed runtime types available via explicit imports.

### Bind each provider to its model once

The SDK binds a provider and a model ID into an owned model handle with
per-model generation options. Supply explicit-key and opt-in environment
constructors for OpenAI, Anthropic, Gemini and Bedrock, including region
selection for Bedrock. Accept any existing ModelProvider through the same
handle. Keep environment lookup in SDK helpers. Reject missing credentials
without fallback or a network request. Reuse existing adapter validation.

### Use one bounded execution path

Build an owned registration once and use it for prompts, chats and application
registration. Keep the existing eight-call default unless overridden. Reject
missing models, invalid limits and duplicate tools at build time. Run synchronous
construction and execution that can block on a blocking worker. Propagate
execution control into the provider and tool loop. Dropping a future cannot
guarantee interruption of arbitrary synchronous code. Keep prompt results
stateless and avoid implicit durable run records.

### Keep memory explicit

A fresh chat has its own transient history. Use the agent's configured window,
with zero disabling history. Long-term memory remains disabled by default.
A persistent session is resolved through the host with a verified principal,
agent and conversation ID. Never accept an arbitrary user string as proof of
identity. Validate memory backend availability and retention bounds before use.
Preserve ordered tool pairs, redaction, specialist isolation and explicit writes.
A stateless prompt never reads or writes a user's memory.

### Preserve typed tools

Keep the current single-request Result-returning attribute syntax. Introduce
an explicit #[tool(args)] form for named parameters, including one scalar.
Generate a named object schema and a registration handle in the companion
module. Use .tool(quote::register()) so a Rust function item and its generated
metadata stay unambiguous. Support plain serializable returns and Result<T>.
Keep macro expansion in packages/macros.

### Compose applications from the same registrations

Translate builder inputs into existing validated configuration. Separate a
channel's host credentials from each agent's access policy. Keep workflow
graphs, triggers, identities and deployment settings available via typed
advanced configuration. Reuse existing launch and adapter wiring.

### Simplify workflows and operational controls

Use one workflow builder for typed sequential steps and named parallel
branches, joins, approvals and explicit transitions. Preserve node keys,
versions, bounded loops, idempotency declarations and resume behavior.
Keep the existing graph API for advanced cases. A common run handle carries
the run ID for inspection, events, cancellation, approval and child operations.
Direct prompts remain distinct from recorded execution. Require authorization
on every operation, including operations invoked through handles.

### Resolve configuration once

Keep existing explicit settings and bootstrap rules. Document precedence for
each setting and reject incompatible sources at startup. Default local examples
to memory and fixtures. Enable persistent storage, remote channels, live models,
tracing exporters and schedules explicitly. Keep durable workflow state,
conversation history and long-term memory separate. Reuse authenticated
metrics and existing progress events. Do not log prompts, credentials or tool
payloads by default.

### Simplify HTTP without a parallel route tree

Keep the /v1 routes and authenticated principal binding. On the synchronous
chat route, accept a content-only input through a separate wire decoder to
avoid changing required Rust fields. Issue fresh event and thread IDs for that
form and return them with the run ID. Require both identifiers for the legacy
form and preserve its response. Reject partial identifiers. A content-only
retry creates a fresh turn, so clients needing retry safety must choose an
event ID before sending. Preserve SSE framing, cursor replay, early run IDs,
webhook deduplication, signed Slack callbacks and health and metrics access.
Do not expose local approval commands over HTTP as a side effect of parity.

### Simplify CLI and errors

Group commands under agents, workflows and runs. Use the existing CLI entry
point, with context-specific help and an opt-in --json mode. Keep prior
spellings, positional parsing, output and exit behavior as compatibility paths.
Delegate both syntaxes to the same operation. Preserve current authentication
and explicit caller bindings. Document error categories alongside existing
HTTP statuses and map new CLI errors to actionable, redacted diagnostics.
Keep structured output separate from logging.

## Risks / Trade-offs

A second execution path could bypass policy checks. Compare direct and hosted
runs using the same fixtures. A larger dependency tree could undermine the
simpler API. Check the crate graph and keep core vendor-independent. Prevent
accidental credential exposure by testing redacted errors. Test compile-time
diagnostics for unsupported macro signatures and ambiguous tool names.

## Migration Plan

Ship the facade alongside existing APIs. Turn examples.md into executable
tests and update the three example applications in stages. Keep stable CLI
commands, run formats, release identifiers and checkpoint compatibility.
Retain legacy compilation fixtures so each example can revert independently.
Publish a mapping from existing registration calls to builder equivalents.
Freeze HTTP/CLI fixtures before adapter changes. Introduce new forms alongside
legacy ones. Verify Studio and automation consumers before recommending new
forms. Roll back new adapter forms independently without rewrites of stored
runs. Any destructive removal needs a later, separately reviewed change.

## Open Questions

None blocking. Treat the proposed method spellings in examples.md as the
initial design and reconcile them against compile tests before release.
