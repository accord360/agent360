# Model providers

Use one model binding with `AgentBuilder::model`. Import the SDK prelude.
For example, `Gemini::from_env()?.model("gemini-3.1-flash-lite")` reads
GEMINI_API_KEY. OpenAI and Anthropic read OPENAI_API_KEY and ANTHROPIC_API_KEY.
Bedrock reads AWS_REGION and AWS_BEARER_TOKEN_BEDROCK. Each client also accepts
an explicit `agent360_sdk::ApiKey` via new (region first for Bedrock).
Missing credentials fail configuration. Choose `Model::new(EchoProvider, "fixture/echo")`
with the echo tool for offline use. Pass any custom ModelProvider to Model::new
or an Arc to Model::shared. Use temperature, max_tokens, thinking or options
on the binding before attaching it.

## Provider contract

`agent360-core::ModelProvider` is the single object-safe synchronous interface for
OpenAI, Anthropic, Gemini, Bedrock, the Echo fixture and custom providers. SDK reexports the neutral
contracts. Concrete adapters live in `agent360-providers`; core has no HTTP,
credentials or vendor dependencies. Applications register them through the existing
provider/agent APIs without branching on vendor protocol.

## Operation negotiation

Use `Model::capabilities()` or `ModelProvider::capabilities(model_id)`.
The [offline example](../packages/sdk/examples/grants.rs) runs with
`cargo run --locked -p agent360-sdk --example grants`. Call
`caps.support(operation)` for a version-checked result. The options list
describes the adapter vocabulary. Use `caps.reasoning` for the selected
model’s reasoning limits. Individual adapters continue to validate actual
option values and combinations before sending a request.

| Support | Meaning |
| --- | --- |
| Tested | Passing evidence names the same adapter, version, model, operation, environment and suite |
| Declared | The adapter advertises the feature without matching test evidence |
| Preview | Experimental support only |
| Unsupported | This operation is unavailable through the adapter |
| Unknown | No claim, failed evidence or a mismatched evidence record |

Use `Model::require(ModelOperation::ToolCalls)` or
`GenerationOptions::required_operations` to require passing evidence.
Requirements accumulate across model option changes. Unsupported or unverified
requirements produce `UnsupportedFeature` before transport. Existing calls
without explicit requirements can still use declared or unknown profiles.
The SDK checks the configured binding at build time and application calls
use checked completion on the effective model, including overrides. Direct
custom provider authors should call `preflight` in their own `complete`
or use `complete_checked`. Older custom implementations keep their raw
trait entry point. Use `..Default::default()` for options literals.

The built-in text and tool evidence comes from
[negotiated_text_and_tool_roundtrips](../packages/providers/tests/protocol.rs).
It covers OpenAI o3, Anthropic claude-sonnet-4-5, Gemini gemini-2.5-flash,
Bedrock openai.gpt-oss-120b-1:0 and fixture/echo with exact IDs. These are
offline adapter checks only. They do not certify live access, pricing,
endpoint configuration or vendor behavior. Re-run the suite and review the
evidence version when bumping the adapter package. Other models do not
inherit these results. Image input, native streaming and provider-enforced
structured output are unsupported by these built-in adapters. Prompt-based
JSON validation and progress SSE are separate application features.

## Native provider deltas

The [offline example](../packages/sdk/examples/deltas.rs) compares a native
word stream with ordinary completion. Run
`cargo run --locked -p agent360-sdk --example deltas`. The
[protocol tests](../packages/core/tests/deltas.rs) also cover interleaved
tool calls, incomplete JSON, cancellation, invalid finishes and size limits.

Implement `StreamingModel::start` on a provider and return `Some(self)` from
`ModelProvider::streaming`. Report passing evidence for the exact adapter
version, model and `ModelOperation::Streaming`. A synchronous provider leaves
the stream binding absent. Built-in HTTP adapters still use whole responses.
Passing `Model::require(ModelOperation::Streaming)` selects the native path
in the default loop. Checked completion fails before transport if either the
binding or the evidence is missing. No ordinary completion is split into
synthetic deltas.

A trusted local consumer can call `stream_checked(&provider, &request, observe)`
directly. Pulls and observations alternate on the calling thread, which
provides backpressure. The observer can receive **private, provisional**
model text and tool arguments before application processors and approval
checks. Keep these out of diagnostics, public status, and side effects.
The agent loop uses the assembled response for its usual processor, budget,
batch validation and authorization checks. Use a blocking worker in async hosts.

- Emit `Text` fragments or one `ToolStart` per call followed by
  `ToolArguments` fragments tagged with that ID. Calls may interleave.
  The response preserves order of first appearance and joins adjacent text.
  Every call must decode as a complete JSON object.
- Emit exactly one `Finish` followed by end of stream. The observer receives
  finish only after the complete response passes protocol validation.
  Any interruption, duplicate ID, invalid arguments or trailing data fails
  the response. Usage, response ID and opaque continuation are absent in
  this first delta format. Only enable it for models that support that contract.
- Each model response allows 4,096 deltas including finish, 1 MiB of total
  UTF-8 text, names, repeated IDs and fragments, and 60 seconds or the
  earlier turn deadline. The shared cancellation flag is checked around
  pulls and observations. The adapter must bound wire buffers and honor
  control during blocking calls. The runtime cannot interrupt arbitrary I/O.

## Use an adapter

Add `agent360-providers` and the SDK (or core) to your application. Explicitly
resolve a credential in your host, outside model-visible configuration:

```rust,ignore
use agent360_providers::{ApiKey, OpenAiProvider};
use agent360_sdk::{Message, ModelProvider, ModelRequest, Role};

let key = ApiKey::new(std::env::var("OPENAI_API_KEY")?)?;
let provider = OpenAiProvider::new(key)?;
let request = ModelRequest::new("your-supported-model", vec![
    Message::text(Role::System, "Answer concisely."),
    Message::text(Role::User, "Hello"),
]);
let response = provider.complete(&request)?;
println!("{}", response.final_text()?);
```

For the other adapters, use `AnthropicProvider::new(key)` or
`GeminiProvider::new(key)` and a compatible model ID. Environment loading is the
host's choice: commonly `ANTHROPIC_API_KEY` or `GEMINI_API_KEY`. The adapters never
scan the environment or load dotenv themselves. Direct Cargo examples remain deterministic
and credential-free by default; the GTM Compose API selects Gemini Flash-Lite
and requires a key. Choosing a real adapter sends billable requests.

`Arc<dyn ModelProvider>` works with bulk application registration or
`register_owned_agent`; borrowed providers work with `register_agent`. Agent
configuration uses the same typed options:

```rust,ignore
use agent360_sdk::{Agent, GenerationOptions, ReasoningEffort};
let agent = Agent::new("helper", "Answer carefully", "o3")
    .with_model_options(GenerationOptions {
        max_output_tokens: Some(4096),
        reasoning_effort: Some(ReasoningEffort::High),
        ..Default::default()
    });
```

Function-authored `AgentOptions` also has a `model_options` field. Both paths
forward options unchanged to the common request. Direct model tasks retain their
existing provider/model selection and use default generation options; callers
needing per-step inference overrides can invoke a configured agent or use a
custom task calling the same provider interface.

## Bedrock

Pass a Bedrock API key and a commercial AWS region to the constructor.
Choose a model that supports [Bedrock Runtime Chat Completions](https://docs.aws.amazon.com/bedrock/latest/userguide/inference-chat-completions.html)
in that region. The model ID passes through unchanged. This adapter uses bearer
authentication. IAM credential discovery, SigV4 and Converse are outside its scope.

```rust,ignore
use agent360_providers::{ApiKey, BedrockProvider};
let key = ApiKey::new(std::env::var("AWS_BEARER_TOKEN_BEDROCK")?)?;
let provider = BedrockProvider::new("us-east-1", key)?;
```

## Add a custom provider

For a bearer-authenticated Chat Completions service, configure the API root.
Agent360 appends `chat/completions`. Use a trusted URL from host configuration,
a unique static ID and a key issued for that URL. For example, an application
can register [OpenRouter](https://openrouter.ai/docs/quickstart) directly.

```rust,ignore
use agent360_providers::{ApiKey, OpenAiProvider, TransportConfig};
use std::sync::Arc;

let provider = OpenAiProvider::compatible(
    "openrouter",
    ApiKey::new(std::env::var("OPENROUTER_API_KEY")?)?,
    TransportConfig::new("https://openrouter.ai/api/v1/"),
)?;
app.register_provider("openrouter", Arc::new(provider))?;
```

For [Vercel AI Gateway](https://vercel.com/docs/ai-gateway), use
`vercel-ai-gateway`, `AI_GATEWAY_API_KEY` and `https://ai-gateway.vercel.sh/v1/`.
These are application examples. Bedrock and compatible endpoints share text,
function tools, usage and error handling. They send `max_completion_tokens` when
a limit is set and reject explicit thinking and reasoning controls. Check model
support for each option. Test fixtures do not verify live gateway behavior.

For a different protocol, wrap an existing synchronous client in `provider_fn`.
Here the application supplies a client that accepts the full message history.

```rust,ignore
use agent360_providers::*;
let provider = provider_fn(
    ProviderDescriptor { id: "internal", ..Default::default() },
    move |request| {
        let text = client.generate(&request.model, &request.messages)
            .map_err(|_| ProviderError::new("internal", ProviderErrorKind::Transport))?;
        Ok(ModelResponse::text(&request.model, text))
    },
)?;
app.register_agent("helper", agent, &provider, vec![])?;
```

The callback defaults to text. Set `tool_calls: true` to accept tool definitions
and return structured calls. List supported generation options in `options`.
The wrapper validates inputs and outputs, rejects undeclared options and checks
cancellation before and after the callback. The client owns in-flight cancellation,
timeouts and credential handling. Keep raw client errors out of model responses.
Implement `ModelProvider` directly for custom extensions or per-model reasoning
capabilities. No central provider list or runtime modification is required.

## Supported APIs and common options

| Adapter | Protocol | Authentication | Default API root |
| --- | --- | --- | --- |
| OpenAiProvider | Chat Completions | Bearer key | `https://api.openai.com/v1/` |
| AnthropicProvider | Messages, explicit `2023-06-01` header | `x-api-key` | `https://api.anthropic.com/v1/` |
| BedrockProvider | Bedrock Runtime Chat Completions | Bedrock bearer key | `https://bedrock-runtime.{region}.amazonaws.com/openai/v1/` |
| GeminiProvider | Developer API generateContent, `v1beta` | `x-goog-api-key` header | `https://generativelanguage.googleapis.com/v1beta/` |

Anthropic's `with_config` accepts a version header; changing it requires retesting
compatibility. Model IDs are always caller-selected. Gemini accepts a bare model
ID or `models/` prefix and rejects unsafe path characters. No adapter promises
that every model on the selected API supports tools or every common option.

Requests carry ordered messages, tool definitions and `GenerationOptions`:

- Optional positive `max_output_tokens`. Anthropic uses 4096 when omitted because
  its protocol requires `max_tokens`; the other adapters omit the field.
- Optional finite nonnegative `temperature` (OpenAI/Gemini at most 2; Anthropic at
  most 1) and `top_p` in (0, 1]. Model-specific restrictions still apply.
- Nonempty `stop_sequences` (OpenAI at most four; Gemini at most five).
- `tool_choice`: Auto, None, Required or Named(tool name). Required/named choice
  needs registered tools. Forced tools incompatible with thinking are rejected.
- Optional `reasoning_effort` and `thinking`, described below.

`descriptor()` reports adapter features and translatable option names;
`reasoning_capabilities(model)` gives conservative support for inference controls.
A capability is not a guarantee of availability, model access or identical model
behavior. Remote model-specific rejections are classified errors. No model
catalog network call is performed.

## Thinking and reasoning effort

These controls configure inference, not private chain-of-thought visibility.
Effort and thinking level are distinct qualitative model-native controls; their
labels do not imply equal compute, latency or token counts across providers.
No control is automatically converted into a numeric budget or another control.
Omitting both preserves native defaults.

- `ReasoningEffort`: None, Minimal, Low, Medium, High, Xhigh, Max. An adapter/model
  supports only the subset shown by its capability profile.
- `Thinking`: Disabled, Adaptive, Level(ThinkingLevel), Budget(positive tokens).
  Thinking levels are Minimal, Low, Medium, High, Xhigh, also model-dependent.
- OpenAI maps effort to `reasoning_effort`; it rejects all explicit Thinking modes.
- Anthropic maps effort to `output_config.effort`, adaptive thinking to
  `thinking.type=adaptive`, and manual budgets to `type=enabled,budget_tokens=N`.
  A manual budget must be at least 1024 and strictly below effective max output
  tokens. Thinking display is omitted; signed thinking stays opaque.
- Gemini maps thinking to `generationConfig.thinkingConfig.thinkingLevel` or
  `thinkingBudget`. Adaptive budget is -1; disabled budget is 0 where supported.
  Gemini rejects `reasoning_effort`; use a thinking level or budget explicitly.

The following is the **implemented conservative profile set**, verified with
local protocol fixtures, not paid live calls or an exhaustive model catalog.
Unlisted IDs (including unlisted dated snapshots) reject explicit inference
controls locally. They can still be used for ordinary text/tool requests, subject
to vendor support. Extend profiles only with official documentation and tests.

| Provider/model ID | Explicit inference controls |
| --- | --- |
| OpenAI `o3`, `o3-mini`, `o4-mini` | Effort low/medium/high |
| OpenAI `gpt-5`, `gpt-5-mini`, `gpt-5-nano` | Effort minimal/low/medium/high |
| OpenAI `gpt-5.1` | Effort none/low/medium/high |
| OpenAI `gpt-5.2`, `gpt-5.4`, `gpt-5.5` | Effort none/low/medium/high/xhigh |
| Anthropic `claude-opus-4-5` / `claude-opus-4-5-20251101` | Effort low/medium/high; disabled or budget 1024–128000, below output limit |
| Anthropic `claude-sonnet-4-5` / `claude-sonnet-4-5-20250929`, `claude-haiku-4-5` / `claude-haiku-4-5-20251001` | Disabled or budget 1024–64000, below output limit |
| Anthropic `claude-opus-4-6` | Effort low/medium/high/max; adaptive/disabled/manual budget (legacy), below output limit |
| Anthropic `claude-sonnet-4-6` | Effort low/medium/high; adaptive/disabled/manual budget (legacy), below output limit |
| Anthropic `claude-opus-5-5`, `claude-sonnet-5-5` | Effort low/medium/high/xhigh/max; adaptive only |
| Anthropic `claude-haiku-5-5` | Effort low/medium/high/xhigh/max; adaptive; disabled only at high effort or below |
| Gemini `gemini-3-pro-preview` | Thinking level low/high |
| Gemini `gemini-3.1-pro-preview`, `gemini-3.8-flash`, `gemini-4-carbon`, `gemini-4-argon` | Thinking level low/medium/high |
| Gemini `gemini-3-flash-preview`, `gemini-3.1-flash-lite`, `gemini-3.5-flash-lite`, `gemini-3.6-flash` | Thinking level minimal/low/medium/high |
| Gemini `gemini-4-neon`, `gemini-4-hydrogen` | Thinking level low/medium/high/xhigh |
| Gemini `gemini-2.5-pro` | Adaptive or budget 128–32768; cannot disable |
| Gemini `gemini-2.5-flash` | Adaptive, disabled or budget 1–24576 |
| Gemini `gemini-2.5-flash-lite` | Adaptive, disabled or budget 512–24576 |

The Anthropic 4.6 budget ceilings are 128000 (Opus) and 64000 (Sonnet), also
constrained by `max_output_tokens`. Manual thinking budgets are legacy on 4.6.
The profile intentionally does not enable every currently advertised effort/model
combination. Availability and retirement remain vendor-controlled.

Sampling/combination checks are conservative: known OpenAI reasoning profiles
reject temperature, top-p and stop sequences unless effort is explicitly None.
Anthropic rejects setting temperature and top-p together, or sampling/forced tool
choice with explicitly enabled/adaptive thinking or known always-on thinking.
High-end effort cannot combine with disabled thinking. Chat tool requests for
`gpt-5.6*` and `gpt-6*` are rejected conservatively because support requires
model/API-specific treatment; this adapter does not switch to Responses API.
Unsupported settings return `UnsupportedFeature`; malformed values or budgets
return `InvalidRequest`, before any network call.

## Model turns and execution

`Message` carries ordered `ContentBlock` values: Text, ToolCall and ToolResult.
Calls have IDs, names and JSON-object arguments; results correlate by ID and name.
A response includes content, finish reason, model identity, optional usage and
optional response ID. Missing token usage stays unknown. Gemini uses the requested
model ID when `modelVersion` is absent. Costs are not calculated.

Opaque `Continuation` envelopes retain adapter-required context such as Gemini
thought signatures and Anthropic thinking blocks. Debug output redacts envelope
data. Explicit serialization retains it for continuation and therefore requires
normal host access/retention controls. It is excluded from final answer text.
Foreign provider context and inconsistent replay content are rejected. Switching
provider/model in the middle of a tool turn is not supported.

The loop validates a complete batch before effects, runs calls sequentially and
returns all results under the original IDs. Gemini receives synthetic internal
IDs only when the API omits IDs; those are not falsely echoed as native IDs.
Mixed text and calls continue the loop. A batch consumes one model-call budget
slot. A later execution failure stops subsequent calls and records prior effects;
a batch is not a transaction and no effect is retried automatically.

The adapters reject truncated, refused, unsupported, malformed or ambiguous
multi-candidate responses; they do not silently take the first candidate, drop
unknown blocks or execute tools. Hosted tools and multimodal blocks are unsupported.

## Transport and diagnostics

`TransportConfig` accepts a versioned API root, finite total timeout (default 60
seconds) and response cap (default 8 MiB). Successful bodies are bounded even when
chunked. HTTP redirects and automatic retries are disabled. HTTP status and a
numeric Retry-After are retained where available; raw remote messages, URLs,
headers and bodies are never included in public errors. Constructors validate
empty/invalid header keys and unsafe URLs. `ApiKey` has redacted Debug and cannot
be serialized.

HTTPS is required. An explicit `allow_loopback_http` supports localhost/loopback
fixtures only; it does not enable plaintext remote credentials. Alternate HTTPS
roots receive the configured credentials, so configure only trusted endpoints.

Completion and client construction are blocking: async hosts must run these on
an appropriate blocking worker outside an async runtime. Built-in HTTP waits observe shared
cancellation and deadlines. See [run control](RUN_CONTROL.md). Failures use common `ProviderErrorKind`
values with provider/status metadata and convert to core Error at executor seams.

Provider extensions are namespaced and protected. This release accepts only null
or an empty extension object: no vendor extension keys are allowlisted yet.
Unknown keys fail rather than overwrite common options or transport/authentication.

## Verification and limits

`cargo test -p agent360-providers --locked` exercises local HTTP fixtures, shared
contracts, native request fields, multi-tool rounds, inference controls, safe
errors, timeouts, redirects and response bounds. It needs loopback permission,
but no real keys or vendor service. Workspace tests cover the migrated callers
and credential-free examples. No paid live call or vendor conformance claim is
part of this implementation.

Deferred: Responses and Interactions APIs, Azure/Vertex, Bedrock Converse and SigV4, OAuth, vendor HTTP streaming,
async model traits, guaranteed remote request cancellation, embeddings, multimodal, built-in hosted tools,
automatic retry/fallback, model catalog discovery, billing and cross-version live
run migration. The complete Phase 1 experience remains unfinished.

Official protocol and inference references consulted:

- [OpenAI Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)
- [OpenAI reasoning](https://developers.openai.com/api/docs/guides/reasoning?api-mode=chat)
- [Anthropic Messages](https://platform.claude.com/docs/en/api/messages/create)
- [Anthropic effort](https://platform.claude.com/docs/en/build-with-claude/effort)
- [Anthropic thinking](https://platform.claude.com/docs/en/build-with-claude/thinking)
- [Gemini generateContent](https://ai.google.dev/api/generate-content)
- [Gemini thinking](https://ai.google.dev/gemini-api/docs/thinking)


## Runnable low-cost Gemini path

The [GTM/HR application](../apps/examples/gtm-agents/README.md#low-cost-gemini-configuration)
uses Gemini in its Compose API configuration. Default real model:
`gemini-3.1-flash-lite`, minimal thinking, 1024 output tokens per completion and
four model calls per invocation. Direct Cargo runs select it with
`AGENT360_EXAMPLE_MODEL_PROVIDER=gemini` and `GEMINI_API_KEY`; override its model
with `AGENT360_EXAMPLE_MODEL`. Fixture mode remains available and is the direct
Cargo default. The Echo demo does not use Gemini credentials.

## Visible activity during chat

The main agent now emits **application lifecycle status**, independent of Gemini,
Anthropic or OpenAI protocol. Examples are “Working on your request…”, “Using
qualify_lead…”, “Finished qualify_lead.” and “Preparing your response…”. These are
truthful execution phases, not generated thoughts or summaries. No provider
reasoning content is requested or promoted to display text by this feature;
continuation signatures and thinking blocks remain opaque. Minimal-thinking
Gemini may produce no public thought summary, and statuses do not depend on one.
This does not change model effort, token limits or model-call budgets.

Each surface renders the same activity contract using its own conventions:

- **Slack:** native thinking/loading labels show actual execution phases. Final
  answers are ordinary, idempotently delivered thread replies. We use the
  supported `assistant.threads.setStatus` compatibility API for free-text tool
  labels; Slack bridges it to Agent sessions. Empty status explicitly clears the
  indicator after success, failure or an approval pause. The newer
  `agents.sessions.setStatus` accepts lifecycle enums rather than these labels.
- **CLI:** direct agent, workflow and message commands show phases on stderr,
  updating one terminal line or printing plain lines when redirected. Final text
  or JSON remains on stdout. Command completion/failure ends the indicator.
- **Web/API:** live SSE status includes an `active` boolean. A frontend can show
  a thinking indicator while true and clear it on false, result, error or
  disconnect. This repository has no web-chat or Studio frontend; it provides the
  client contract rather than claiming a rendered chat interface. Non-streaming
  HTTP responses cannot deliver intermediate status.

The generated Slack manifest enables current `agent_view`, with `assistant:write`
for that surface and existing `chat:write`/`im:history`. The unimplemented Tasks
tab is disabled. `message.im` and `agent_session_stopped` are subscribed; native Stop
uses the shared root-run cancellation path. App configuration changes may require workspace reinstallation to
grant the new scope; never copy credentials into a manifest. See Slack's
[native status API](https://docs.slack.dev/reference/methods/assistant.threads.setStatus/)
and [manifest reference](https://docs.slack.dev/reference/app-manifest/).

Status is observational: network/store failure cannot replay tools or change the
agent result. Unchanged native labels are coalesced and known rate-limit windows
are honored; rate-limited terminal cleanup remains pending for maintenance retry.
Slack's compatibility indicator also expires after two minutes without a reply;
we do not synthesize background thought events to keep it alive. Display failure
can leave status stale until expiry/operator action, but ordinary final delivery
retains existing retry/reconciliation behavior. Existing persisted message-mode
requests finish using their original message timestamp. Hosts without the Agent
experience can explicitly choose `SlackWebDelivery::with_message_progress()`;
there is no silent fallback that pretends a normal message is native thinking.

Live `POST /v1/agents/{agent}/chat/stream` emits `agent_status` SSE frames separately
from `execution`, `result` and `error` frames:

```json
{"sequence":1,"status":{"agent":"gtm","phase":"started","tool":null},"message":"Working on your request…","active":true}
```

Status appears before a blocking model completion finishes and between tool/model
calls. Pending statuses precede the final result. Their sequence is local to the
request and has no SSE `id`; `Last-Event-ID` and `GET /v1/runs/{run}/events` replay
only existing durable execution history. A bounded 256-frame queue reports
`agent_status_gap` with a dropped count if a client falls behind. Disconnect does
not cancel execution. Clients should clear status on final result/error or show
disconnection rather than leave a stale working indicator. Model-token delivery over SSE
and public async model traits remain deferred.

Local fixtures verify native Slack status/clear/final/failure/rate-limit behavior, legacy message-mode compatibility, CLI output separation and early
SSE status while a model is blocked, ordered safe events, overflow notification,
disconnect continuation and observer restoration for queued workflows. No
synthetic live Slack message is required to validate or activate this behavior.

## Slack answer formatting

Final answers use Slack's native standard-Markdown block, preserving model
paragraph breaks, headings, bold, lists, links and code. The same renderer handles
normal thread replies and legacy message-mode replacements. The original full
text is retained as the plain accessibility/notification fallback, with legacy
mrkdwn disabled; fallback notifications may show Markdown punctuation literally.
The 12,000-character Markdown-block limit is checked using Unicode characters.
Longer responses fall back to plain text without local truncation, subject to
Slack's existing overall message limits. Native thinking labels remain separate
and plain. No change is made to provider-independent model text or web/CLI output.

For Slack manifests, an optional `PUBLIC_BASE_URL` on a Socket Mode connection now
also supplies `settings.interactivity.request_url` using
`/v1/slack/{surface}/interactivity`. Socket Mode remains enabled, and no HTTP event
URL is added. HTTP callbacks still require configured signature verification;
Socket Mode continues to deliver its actions over the socket. Omit the public
origin to retain a URL-free Socket Mode manifest. The GTM connection uses
`AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_PUBLIC_BASE_URL`.

### Profile evidence matrix

| Explicit need | Required evidence and transport |
| --- | --- |
| Text input or text output | The text request and response representation and a tested text operation |
| Image input or output, audio or video in either direction | Unavailable in the current message transport, even with an adapter declaration or opposite-direction proof |
| Tool calls or structured output | Matching tested operation for the exact adapter version and model |
| Streaming | A streaming implementation and matching tested operation |
| Live verification | Every required operation has live evidence. A live-only request without other needs requires live text. |
| Cost or latency preference | Advisory only. No eligibility, price or speed guarantee. |

A profile combines explicit needs with those of the consumer. A failed, blank-suite,
mismatched or untested operation fails closed. Offline tests cover the protocol
only. The displayed scope is the weakest required proof. Ordinary means no
strict operation was requested and existing adapter preflight still applies.
See `profile_evidence_needs_direction_transport_and_exact_scope` in the core tests.
