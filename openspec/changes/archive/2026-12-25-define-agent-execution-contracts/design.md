# Typed agent execution and permissions

## Context

Adapter evidence in map-rust-capability-coverage. Keep ordinary direct calls available.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [host](specs/application-registry/spec.md) | [ApplicationBuilder and Host compose registered agents and workflows](../../../../packages/sdk/src/host.rs) | `Registry::resolve(Key, Scope) -> Descriptor` |
| [author](specs/component-authoring/spec.md) | [Rust macros and typed component registration](../../../../packages/sdk/src/authoring.rs) | `Project::validate(Manifest) -> Diagnostics` |
| [auth](specs/run-control/spec.md) | [Verified callers, runtime users and surface bindings](../../../../packages/application/src/identity.rs) | `Authorizer::check(Subject, Action, Resource) -> Grant` |
| [model](specs/model-providers/spec.md) | [Synchronous provider protocol and native structured tool calls](../../../../packages/providers/src/lib.rs) | `ModelAdapter::capabilities(ModelId) -> ModelCaps` |
| [agent](specs/agent-execution/spec.md) | [Bounded model loop and stateless prompts](../../../../packages/application/src/model_loop.rs) | `Agent::turn(TurnInput, Limits) -> TurnOutcome` |
| [session](specs/agent-sdk/spec.md) | [Chat sends messages and RunHandle inspects and controls graph runs](../../../../packages/sdk/src/host.rs) | `Session::submit(Message, RequestId) -> RunId` |
| [tool](specs/agent-execution/spec.md) | [Registered typed tools validate inputs before dispatch](../../../../packages/application/src/model_loop.rs) | `ToolRegistry::invoke(AuthorizedCall) -> Receipt` |
| [processing](specs/agent-processors/spec.md) | [Fixed validation and domain-specific guards](../../../../packages/application/src/model_loop.rs) | `Processor::apply(Stage, Frame) -> Decision` |
| [stream](specs/model-providers/spec.md) | [Complete model responses and opaque continuation data](../../../../packages/core/src/model.rs) | `StreamingModel::start(Request) -> DeltaStream` |

## Goals / Non-Goals

A single SDK turn should enforce the same limits and permissions whether it streams, calls tools or completes synchronously. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Resolve authorized descriptors before admission. Drive synchronous and streaming providers through one normalized turn state machine. Buffer partial arguments by call identity and defer effects until the full batch validates.

Keep the current prompt and chat entry points as convenience wrappers. Compile declarations once into a catalog keyed by component kind and stable ID. At dispatch, resolve a pinned descriptor, check the principal again and track remaining budget through each processor. A synchronous adapter can produce a terminal response but must never advertise token deltas. Start with a synthetic turn covering two correlated tool calls, one invalid, and assert zero dispatches.

First end-to-end fixture — when an authorized provider sends a complete validated tool call in three fragments, the agent assembles one call and emits one correlated completion.

## Implementation notes for scoped discovery and authoring

The trusted host supplies a discovery scope when constructing a registry view.
The view resolves exact catalog keys and carries release and workflow versions.
The private HTTP projection uses existing Studio grants. Application configuration
already represents the project manifest, so `ApplicationConfig::validate_manifest`
provides preflight diagnostics without introducing a parallel project type.
Keep the existing shared executable namespace. Multiple attachments may refer
to a single tool contract, while duplicate declarations and incompatible schemas
fail registration. See [SDK discovery](../../../../docs/API.md#scoped-registration-discovery)
and [authoring](../../../../docs/AUTHORING.md#registration-and-schema-checks).

## Implementation notes for grants and model operations

The application owns a host-supplied, optional authorizer. It checks exact
operation-bound grants in addition to existing caller checks. The policy
must be fast enough for each SSE frame. A caller decision can enable automatic
recovery, so both decision and resume rights are needed before saving it.
Caller-driven continuation checks the original reviewer and current rights.
Trusted worker recovery has a separate lifecycle. See [run controls](../../../../docs/RUN_CONTROL.md#revocable-caller-grants).

Explicit model requirements need matching evidence. Keep ordinary synchronous
calls compatible, including custom providers. Use offline fixtures with a
pinned adapter version and inspect evidence again after selecting a model.
See [model operations](../../../../docs/PROVIDERS.md#operation-negotiation).

## Implementation notes for bounded turns and sessions

`BuiltAgent::turn` and `AgentLoop::turn` bind the resources a plain agent
definition lacks. One loop enforces [shared call limits and cooperative
control](../../../../docs/API.md#bounded-turns) for prompts and hosted agents.
The turn outcome distinguishes the execution stop from the last provider
finish, even when the last call was a tool. The schema check is local.

[Session submission](../../../../docs/API.md#concurrent-sdk-sessions) uses text
and opaque strings for request and run IDs, as existing dispatch does. The
host gates local sends by caller and thread across addressed agents. The
blocking worker owns the gate. Dispatch receipts supply persistence and
content checks. The queue has no cross-process coordination. See the
[offline example](../../../../packages/sdk/examples/turns.rs) and the
[turn](../../../../packages/sdk/tests/turns.rs) and
[session](../../../../packages/sdk/tests/sessions.rs) regressions.

## Tool admission, processing and deltas

A turn pins its allowed tools and compiles their declared schemas. The
registry validates the whole batch before issuing single-use calls. The
host checks exact, expiring approvals during admission and immediately
before dispatch. See [receipts](../../../../docs/API.md#authorized-tool-receipts).

[Ordered processors](../../../../docs/API.md#ordered-processors) see read-only
frames. The engine applies masks to working data and only emits fixed
diagnostic codes. Application storage of original inbound events precedes
these checks. The policy runs on assembled responses for both provider paths.

The [stream fixture](../../../../packages/sdk/tests/stream_turn.rs) uses
an evidence-backed local provider, complete JSON assembly and the ordinary
turn loop. It checks one correlated completion and no effects on denial,
incomplete arguments or an invalid later call. Built-in HTTP adapters
remain synchronous. See [stream limits](../../../../docs/PROVIDERS.md#native-provider-deltas).

## Risks / Trade-offs

Buffering increases latency. Bound bytes and time per turn and reject oversized frames.
