# Design

## Context

See [proposal.md](proposal.md) for motivation. Inspection found:

- `packages/core/src/lib.rs` owns `ModelProvider::complete(&ModelRequest)`, a synchronous `Result<ModelResponse>` boundary. `Message` has only role, text and optional tool name; responses are either text or one call without an ID. Extensions are untyped JSON.
- `packages/providers/src/lib.rs` contains only EchoProvider. Application registration already stores `Arc<dyn ModelProvider>`; no vendor selection switch is needed.
- `packages/application/src/model_loop.rs` appends stringified arguments/results and invents report IDs. Workflow model tasks in `config.rs` serialize responses directly; router code in `dispatch.rs` pattern-matches final text.
- `TypedTool` deserializes immediately before invocation; there is no side-effect-free preflight method. Validating a complete batch therefore requires a small tool-contract extension.
- SDK selectively reexports core model types. Example and test fixtures implement the existing contract throughout the workspace. No stable model serialization compatibility is promised.

## Goals / Non-Goals

**Goals:** one provider-independent execution path, explicit common properties, faithful supported tool rounds, and deterministic evidence of each HTTP adapter's behavior.

**Non-Goals:** async/streaming trait redesign, full provider feature parity, live acceptance, provider routing/fallback, model catalog discovery, Azure OpenAI, Vertex AI, Bedrock, OAuth, hosted tools, images/audio, embeddings and durable live-run migration. Applications must offload synchronous completion when calling it from async hosts, as with existing blocking work.

## Decisions

### 1. Evolve the existing core interface rather than add a parallel abstraction

Keep one object-safe `ModelProvider: Send + Sync` in core with synchronous `complete` and a default conservative `descriptor` method. Descriptors expose stable provider identity and feature support (text, function calls and common options); they do not assert all models support every feature. Each HTTP adapter performs local checks for known restrictions and propagates unknown model-specific restrictions as classified provider errors. Avoid a hardcoded exhaustive model catalog.

Use these common concepts, reexported through SDK:

| Contract | Common properties |
| --- | --- |
| Provider descriptor | Provider ID, supported common features/options |
| Model request | Explicit model ID, ordered messages, tool definitions, typed generation options, namespaced extensions |
| Generation options | Optional positive max output tokens, finite nonnegative temperature, top-p in (0, 1], stop strings, tool choice auto/none/required/named |
| Message | Role and ordered text/tool-call/tool-result content, optional namespaced opaque provider continuation data |
| Tool call / result | Stable nonempty call ID, tool name, JSON-object arguments / JSON result with error indicator |
| Model response | Ordered content, returned model ID, finish reason, optional usage, optional response ID, continuation data |
| Token usage | Optional input, output and total counts; unknown stays absent, never fabricated as zero |
| Provider error | Kind, provider ID, safe diagnostic, optional HTTP status and retry-after metadata |

Introduce a typed provider error/result at the completion boundary and convert it to the existing core `Error` for executor/application propagation. Error kinds include invalid request/configuration, unsupported feature/content, authentication/permission, rate limit, timeout, transport, remote server, malformed response, refusal and truncation. Keep the unrelated core error/storage APIs intact. Custom fixtures migrate to the same result type. Factory/constructor errors use the same categories.

Use response/message constructors for text-only fixtures and normalized final-text accessors for consumers. A single response struct with content blocks avoids choosing one branch and losing mixed content; retaining the old exclusive enum would require fragile side channels. Model IDs are caller-selected strings; do not set a moving default model.

### 2. Preserve adapter context without teaching the loop vendor protocols

Assistant turns retain an opaque namespaced continuation envelope identifying their provider. Adapters retain native content required for resubmission (for example signed Gemini parts or Anthropic thinking blocks) there. The loop copies the envelope unchanged; adapters validate ownership and correlate it with normalized call IDs. Preserve private protocol-required thinking context without rendering it as final answer text. Reject unknown content that cannot be represented or safely retained.

Extensions are allowlisted per adapter and cannot overwrite common fields, authentication, messages or transport controls. Do not shallow-merge arbitrary JSON into outbound bodies. Initially allow only explicitly tested extension options; reject unknown keys. Reject foreign continuation envelopes rather than silently replaying them to another vendor. Model/provider switching mid-turn is not supported.

### 3. Implement three native HTTP adapters in `packages/providers`

Split the crate into public adapter modules and private shared transport support. Concrete adapters own credentials and transport config; core contains neither HTTP types nor secret fields. Reuse Reqwest blocking JSON with rustls, already used in adapters. Add dependencies through Cargo tooling and retain `Cargo.lock`.

| Adapter | Initial API | Native translation |
| --- | --- | --- |
| OpenAI | `/v1/chat/completions` | Bearer authentication; role-based messages; function tools; assistant `tool_calls`; correlated tool results; completion-token limit and finish/usage mapping |
| Anthropic | `/v1/messages` | API key and explicit version header; separate system content; required finite `max_tokens` (documented adapter default 4096 when unset); `tool_use` and grouped user `tool_result` blocks |
| Gemini | Developer API `v1beta/models/{model}:generateContent` | `x-goog-api-key` header; system instruction, contents and function declarations; function-call/response parts; continuation signatures; generation config |

OpenAI Chat Completions fits the existing stateless conversation loop; Responses API is a later adapter extension, not a second application interface. Gemini Interactions is outside this initial protocol scope. Verify the selected APIs and pin tested protocol versions/fixtures during implementation; moving documentation examples do not justify widening scope. Preserve provided call IDs; generate deterministic collision-free per-turn IDs only when the wire protocol omits them. Those IDs remain stable through results and reports. Reject duplicate IDs and ambiguous multiple candidate responses; request one candidate where supported.

Normalize finish reasons into stop, tool calls, length, blocked/refused and other/unsupported. Reject length, blocked/refused and unsupported outcomes before execution, including responses that also contain apparently usable calls. Parse argument JSON strictly as objects and validate response structure before exposing executable calls. Allow provider-defined usage fields to remain opaque rather than inventing cross-provider cost or token accounting equivalence.

Reference protocols consulted for planning:

- [OpenAI Chat Completions reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)
- [Anthropic Messages reference](https://platform.claude.com/docs/en/api/messages/create)
- [Gemini function calling](https://ai.google.dev/gemini-api/docs/function-calling)
- [Gemini generateContent reference](https://ai.google.dev/api/generate-content)

### 4. Bound transport and keep diagnostics safe

Use common adapter-local transport settings: validated base URL, total timeout (default 60 seconds), response limit (default 8 MiB) and explicit loopback HTTP opt-in for fixtures. Require HTTPS otherwise; reject URL user-info, fragments and query strings. Build model URL path segments safely. Disable redirects, do not automatically retry and read at most limit + 1 bytes, including chunked responses. Reuse clients across calls.

Credential wrappers implement redacted Debug and never Serialize. Validate empty keys/header values before use. Prefer explicit key constructors; optional explicit `from_env` helpers read only the documented vendor variable when called. No implicit environment scanning or dotenv loading. Never include request bodies, authorization headers, raw remote bodies or full Reqwest URLs in public diagnostics. Preserve safe category/status/request identifiers after validation and bound any safe remote codes. Errors do not dump provider messages that may echo prompts or credentials.

### 5. Adapt execution and all response consumers together

The loop checks a successful response, preserves the whole assistant turn and handles its calls sequentially. Before any effect, check unique IDs, registered tools, object arguments and side-effect-free tool input validation for the entire batch. Add `Tool::validate_input(&Value)` to the core contract; typed tools deserialize without invoking their closures. Require custom tools to implement truthful preflight validation; this is part of the documented source break. Preflight does not promise that dynamic tool execution cannot fail.

Use each original call ID in tool history and `ToolExchange` instead of inventing report IDs. After a runtime tool failure, record history and return failure immediately, without rerunning earlier calls or invoking later ones. A model response with calls consumes one existing model-call budget slot regardless of call count; the current agent budget is not an effect/spend budget. The final text accessor only succeeds on a successful response with no pending calls.

Update workflow model task serialization to the normalized envelope and router final-text extraction; reject router calls before dispatch. Keep registration, provider selection and tool execution outside concrete adapters. Preserve Echo's behavior with a stable fixture call ID and the existing demo output/lifecycle snapshot.

## Risks / Trade-offs

- Synchronous HTTP blocks the caller → finite timeouts; document async-host offloading; do not claim async cancellation.
- Model capabilities differ and change → conservative descriptors, validation of known limits, explicit unsupported errors and a documented supported-feature matrix.
- Source and model-response JSON shape changes → migrate all workspace fixtures/consumers, provide constructors and examples, document the break and reject incompatible history rather than guess.
- Opaque signed content may be sensitive → retain only required continuation fields, never credentials or whole HTTP exchanges, respect existing host retention/access policy and omit from ordinary logs.
- Tool preflight widens the core trait → implement it for typed tools and migrate every custom tool; test a malformed second call causes zero effects.
- A later tool can fail after an earlier effect → preserve reports, fail promptly and state that batches are not transactions.
- Mock success does not prove live model conformance → label all acceptance offline; require a separate explicit live-call authorization and follow-up evidence.

## Migration Plan

1. Add normalized core contracts, constructors and provider errors; migrate custom provider/tool implementations and SDK reexports in one coherent implementation change.
2. Add adapters, loop changes and all response consumers; keep deterministic fixture composition as the default for examples.
3. Document the old-to-new source and direct-model serialized-result changes. Retain existing string-based application conversation records and run snapshots; this change does not reinterpret them as resumable provider transcript state or claim live cross-version run migration.
4. Run offline adapter and workspace checks, then update implemented-status docs. Do not edit main accepted specs until the normal sync/archive workflow.
5. Rollback is a source rollback plus rebuild. Existing lifecycle records remain readable because their shape is unchanged; do not resume an in-flight provider turn across incompatible binaries. No production deployment is included.

## Open Questions

No blocking design decisions remain. Concrete model IDs for any future authorized live smoke tests and safe provider-specific extension additions can be chosen later without changing this scope.

## Reasoning and thinking configuration

The approved scope additionally includes `GenerationOptions.reasoning_effort` and
`GenerationOptions.thinking`. Effort is a qualitative, model-native enum (`none`,
`minimal`, `low`, `medium`, `high`, `xhigh`, `max`). Thinking is a distinct tagged
choice: disabled, adaptive, a named thinking level, or a positive token budget.
Omission preserves native defaults; there is no cross-provider numeric conversion
or automatic effort-to-budget/level mapping. The same trait exposes conservative
`reasoning_capabilities(model)` profiles, with explicit supported efforts, levels,
modes and budget ranges. Unknown model IDs reject explicit reasoning settings;
ordinary text requests can still be sent and vendor validation remains authoritative.

OpenAI maps effort to `reasoning_effort`; thinking modes/levels/budgets are not
supported by this Chat Completions adapter. Anthropic maps effort to
`output_config.effort` and thinking to native adaptive/enabled/disabled config;
manual budgets must fit below the effective `max_tokens`, and forced tools and
sampling controls incompatible with thinking are rejected. Gemini maps thinking
levels or budgets to `generationConfig.thinkingConfig`; it does not treat Gemini
thinking levels as Anthropic/OpenAI effort. Profile-specific ranges, disabled-mode
restrictions and incompatible sampling controls are validated before HTTP. The
initial profile set is conservative and documented, not an exhaustive live catalog.
No extension can override these common controls. Thinking display is omitted when
supported; any required native thinking blocks/signatures remain opaque and are
never included in final text.

Implementation reference documentation checked:
- https://developers.openai.com/api/docs/guides/reasoning?api-mode=chat
- https://platform.claude.com/docs/en/build-with-claude/effort
- https://platform.claude.com/docs/en/build-with-claude/thinking
- https://ai.google.dev/gemini-api/docs/thinking
- https://ai.google.dev/api/generate-content#ThinkingConfig

## Low-cost Gemini runnable path

The approved follow-up chooses GTM/HR as the runnable application. Compose API
startup selects Gemini by default; direct Cargo configuration defaults to fixture
mode. `AGENT360_EXAMPLE_MODEL_PROVIDER` explicitly selects fixture/gemini,
`AGENT360_EXAMPLE_MODEL` defaults to `gemini-3.1-flash-lite` for Gemini, and the
conditionally required `GEMINI_API_KEY` stays in typed secret settings. The same
GeminiProvider instance serves both agents through the common trait. Minimal
thinking is set only for the selected default model, with max output 1024 and
four model calls; model overrides retain native thinking defaults. Gemini and
fixture configurations use distinct release labels. Echo remains unchanged.

Official model/pricing/deprecation documentation checked November 30, 2026 lists
3.1 Flash-Lite as stable with function calling and $0.25/M text input, $1.50/M
output; its listed shutdown is May 7, 2027. Newer 3.5 Flash-Lite costs $0.30/$2.50,
while 2.5 access is restricted to prior users, so 3.1 is the inexpensive usable
default. This selects a documented model, not proof of live access for any key.

## User-visible agent lifecycle status

The clarified requirement is application progress, not model reasoning text.
Core owns AgentProgress/AgentPhase and an optional observational ProgressSink on
Invocation. Default/owned/function-authored model loops propagate that observer
through the normal workflow path, including already-enqueued graph contexts.
Events cover starting, waiting for a model, named tool start/success/failure,
preparing a response, loop completion and failure. They contain no prompt, tool
arguments/results, raw errors or opaque provider metadata. Custom executors can
implement the same contract; private provider content is never reclassified.

SlackWebDelivery posts one thread-scoped status message, stores its timestamp
under the existing installation scope, coalesces unchanged status text, and uses
chat.update for later phases and the final answer. It uses existing chat:write
permission, not a new assistant scope. Additional final messages retain ordinary
idempotent delivery instead of overwriting an earlier answer. Normal terminal
failures replace status with a generic failure; approval pauses show waiting.
Status failure is observational and does not fail or replay tools. Rate limiting
suppresses intermediate updates; final answer delivery keeps existing durable
retry/reconciliation semantics. Ambiguous status creation is claimed before the
external effect and is never blindly repeated. Crash/store/network failure can
leave an unconfirmed status message; this is not an exactly-once status protocol.

Live chat SSE emits agent_status separately from existing execution/result/error
frames. Status sequence numbers are request-local; no SSE ID is assigned to them.
They are not durable or replayed by Last-Event-ID. A bounded 256-frame queue keeps
retained status order, emits agent_status_gap on overload, and does not block or
cancel execution after client disconnect. Pending status is drained before final
result emission. Existing durable execution cursors and scoped replay keep their
meaning. Provider token streaming is still deferred; status appears before and
between blocking completions, not during token generation.

No unsolicited Slack test messages are sent. Verify Slack post/update/final/failure
behavior with local protocol fixtures and SSE timing with a blocked model fixture.
Runtime rebuild can activate status for subsequent user chats without generating
a synthetic live conversation. Existing sender authorization is preserved.

## Native surface refinement (supersedes Slack placeholder default)

Slack uses assistant.threads.setStatus, the supported compatibility API for native
free-text loading labels, so actual tool phase labels remain visible. It requires
chat:write and is bridged to Agent sessions; unlike agents.sessions.setStatus it
accepts the useful free-text phase labels. Clear with an empty status on final,
failure and approval pause, deliver answers/errors with existing durable normal
message delivery. Persist native status mode and known rate-limit retry windows;
coalesce unchanged labels, never replay tools for display failures. Existing
persisted message-mode records finish by their original timestamp, avoiding mixed
rendering for work started before upgrade. New requests default to native mode;
an explicit adapter builder retains message mode for non-agent installations.
CLI observes direct agent, workflow and message execution and writes concise
status to stderr, keeping stdout machine-readable. Web SSE includes an explicit
active boolean for working versus terminal phases; result/error is authoritative
for clearing the client indicator. No frontend is claimed. No cancellation/stop
event subscription is added while cancellation is unsupported.

The manifest enables features.agent_view with a description, assistant:write for
the Agent surface plus existing im:history/chat:write, and disables the unimplemented
Tasks tab. It retains message.im and Socket/HTTP transport-specific behavior.
Native status method and manifest references checked November 30, 2026:
https://docs.slack.dev/reference/methods/assistant.threads.setStatus/
https://docs.slack.dev/reference/methods/agents.sessions.setStatus/
https://docs.slack.dev/reference/app-manifest/

Authorized naming refinement: the GTM registration displays as GTM Bot while its
registry key/routes remain gtm. Generated manifests respect registered display
names for app and bot labels, retaining a safety prefix for reserved/empty
ASCII usernames. The installed Slack app is updated from the endpoint output.

Authorized Slack formatting fix: final replies use a native standard-Markdown
block rather than treating LLM Markdown as legacy mrkdwn. Preserve original
line breaks, code and links; include full original text as the plain notification/
accessibility fallback with mrkdwn disabled. Both new replies and legacy status
replacement use the same renderer. Slack limits cumulative Markdown to 12,000
characters; longer replies use the existing plain-text path without truncating
locally. Existing Slack overall message limits remain. No provider/core formatting
changes or permission/manifest updates are required. Reference:
https://docs.slack.dev/reference/block-kit/blocks/markdown-block/
