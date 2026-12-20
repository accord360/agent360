# Proposal

## Why

Agent360 currently has only deterministic fixture providers and a model contract that cannot represent real providers' correlated or multiple tool calls. Developers need one Agent360-owned interface for Gemini, Anthropic and OpenAI so changing providers does not change agent execution or leak vendor protocols into core.

## What Changes

- Establish `agent360_core::ModelProvider` as the single object-safe interface for all providers, including EchoProvider and custom providers, with common request options, response metadata and capability descriptors.
- Add Gemini, Anthropic and OpenAI HTTP adapters to the existing `packages/providers` crate. Keep credentials, endpoint/version configuration, wire formats and response/error translation inside adapters.
- **BREAKING**: evolve common model/message contracts to preserve tool-call IDs, multiple calls, mixed text/tool responses, usage, finish reasons and opaque provider continuation metadata. Migrate all workspace consumers and fixtures together; document source and serialized-contract migration without claiming stable pre-1.0 compatibility.
- Update the bounded application loop to validate complete proposed tool batches before effects, execute calls sequentially, return correlated results, and retain provider continuation context. Update direct workflow model calls and router handling to consume normalized responses.
- Define offline HTTP protocol/contract coverage and retain the credential-free Echo demo. Paid live calls are outside acceptance for this change.
- Document supported text/function-calling behavior and limitations. Streaming, async execution, multimodal, embeddings, hosted tools, automatic retries/fallback and cloud-specific provider variants remain deferred.

## Capabilities

### New Capabilities

- `model-providers`: Common provider interface, normalized request/response semantics, the three adapters, transport/credential handling and offline conformance.

### Modified Capabilities

- `agent-execution`: Correlated multi-tool execution and validation using the common provider contract while retaining bounded execution and the Echo demo.

## Impact

Core contracts in `packages/core/src/lib.rs`; adapters and dependencies in `packages/providers`; application model loop, workflow model dispatch and routing in `packages/application`; SDK reexports; fixture providers, examples and affected tests across the workspace. Reuse the workspace's blocking Reqwest/rustls approach rather than introduce Rig or LangChain. Update `docs/CORE.md`, `docs/DEVELOPMENT.md`, provider usage documentation and stale implementation-status statements in repository guidance as part of implementation. Runtime remains dependent only on core contracts, and Studio remains a client.

This proposal creates planning artifacts only. The existing platform-foundation change and its outstanding live Slack acceptance are independent and remain untouched.

## Authorized scope addition: reasoning configuration

Expose optional model-native reasoning effort and distinct thinking mode/level/budget through common typed generation options. Adapters own exact mapping and conservative model-specific capabilities; unknown or incompatible explicit settings fail locally rather than being silently ignored. These controls configure inference behavior and do not expose private chain-of-thought.

## Authorized follow-up: low-cost Gemini application configuration

Wire the GTM/HR application's real-provider path to stable `gemini-3.1-flash-lite`,
using the common interface. The Compose API defaults to Gemini with explicit key
setup; direct Cargo defaults and the Echo demo retain credential-free fixtures.
Expose provider/model selectors, fail clearly on missing live credentials, and
bound output and call count without claiming a monetary budget. This supersedes
the earlier blanket statement that every example deployment defaults to fixtures.

## Authorized follow-up: user-visible agent progress

Emit safe lifecycle status from the main agent while it calls models/tools and
prepares the final answer. These are truthful application events, not private
model thoughts. Render activity with each surface's native conventions and expose the
same common events through live chat SSE (see the authorized refinement below). Final answers remain separate from
status data. Opaque continuation/thinking content stays private; provider thought
summary extraction is outside this clarified scope.

## Authorized refinement: native surface indicators

Render the existing safe activity events with each surface's native conventions:
Slack's thinking/loading status with final replies as normal messages, CLI status
on stderr with final output on stdout, and explicit active state on web SSE frames.
There is no web chat/GPUI frontend in this repository; the SSE contract is its
client integration. Update the generated manifest to the current Agent messaging
experience, then fetch the authenticated endpoint and apply it to the installed app.
