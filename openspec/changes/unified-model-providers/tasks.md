# Tasks

## 1. Common contracts and fixture migration

- [x] 1.1 Evolve core model requests, generation options, ordered message/response content, IDs, usage, finish reasons, continuation envelopes and typed provider errors; verify serialization round trips, invalid-option handling and absent-usage semantics in core tests.
- [x] 1.2 Extend the one object-safe ModelProvider interface with a conservative descriptor and common result type; update SDK reexports and fixture providers including Echo; verify a custom core-only provider and all built-ins can be passed through the same trait object.
- [x] 1.3 Add side-effect-free Tool input validation and TypedTool deserialization preflight, migrating custom tools across the workspace; verify malformed input never invokes its closure and existing typed invocation behavior remains covered.
- [x] 1.4 Add convenient text/tool constructors and migrate all message literals and response consumers needed for compilation; deliver source/serialized-response migration guidance in docs/CORE.md and verify examples compile with the new API.

## 2. Adapter transport and configuration

- [x] 2.1 Organize packages/providers into adapter modules and shared transport; add Reqwest/rustls and required dependencies through Cargo tooling, retaining Cargo.lock; verify cargo check -p agent360-providers --locked.
- [x] 2.2 Implement redacted credential configuration, URL validation, explicit loopback opt-in, no redirects/retries, finite timeouts and bounded body reads; verify local HTTP tests cover invalid keys/URLs, redirects, chunked oversized bodies, timeouts and exactly one attempted request.
- [x] 2.3 Implement common-option validation, protected namespaced extensions and safe error classification/status metadata; verify authentication, permission, 429, 5xx, invalid JSON, transport and secret-echoing error fixtures expose no key, prompt, raw body or sensitive URL.
- [x] 2.4 Document transport defaults, explicit credentials/env loading, synchronous-host requirements and extension policy in docs/PROVIDERS.md; verify documentation matches constructor/configuration tests and examples never load real secrets by default.

## 3. Native provider adapters

- [x] 3.1 Implement OpenAI Chat Completions request/response translation, common options, correlated function calls and finish/usage handling; verify local HTTP fixtures assert URL, authentication, system instructions, schemas, mixed text/calls, tool results and final text.
- [x] 3.2 Implement Anthropic Messages translation including explicit API version, system content, max-token default, tool_use and grouped tool_result messages; verify offline text and multi-call round trips, supported continuation context and finish/usage errors.
- [x] 3.3 Implement Gemini Developer generateContent translation including safe model paths, header authentication, system instruction, function declarations/results and signed continuation parts; verify offline round trips with absent/provided call IDs and preserved continuation context.
- [x] 3.4 Run the same behavioral contract suite for all three adapters and Echo where applicable; verify duplicate IDs, invalid/non-object arguments, foreign continuation data, unsupported blocks, refusals, truncation, empty/malformed responses and ambiguous candidates fail without tool effects.
- [x] 3.5 Record tested API/version choices, model-specific option limits and supported text/function features in docs/PROVIDERS.md with official reference links; verify the matrix distinguishes the selected APIs from deferred Responses/Interactions, cloud variants, streaming and multimodal features.

## 4. Application execution integration

- [x] 4.1 Update model_loop.rs to retain full assistant turns, prevalidate tool batches and invoke valid calls sequentially with original IDs; verify two same-name calls, malformed second-call zero-effects behavior, unknown tools, duplicate IDs and mixed-content continuation.
- [x] 4.2 Preserve call IDs in ToolExchange and stop on runtime tool failure with completed/failed history; verify no later calls or automatic effect replay and that model-call budget exhaustion still produces a failed run.
- [x] 4.3 Update config.rs direct-model serialization and dispatch.rs router final-text extraction to normalized responses; verify all adapters use the same envelope and router calls/refusals/truncation cannot dispatch agents or invoke tools.
- [x] 4.4 Add local-HTTP end-to-end agent-loop tests for each real adapter through existing application registration; verify a tool round trip reaches a final response with continuation data and correlated results without vendor branches in application code.
- [x] 4.5 Update docs/CORE.md, docs/DEVELOPMENT.md and affected application/provider examples and implementation-status guidance; verify the Echo CLI output/lifecycle remains unchanged and examples remain credential-free by default. Document no live verification, batch transaction guarantee, async cancellation or full Phase 1 completion.

## 5. Integration verification

- [x] 5.1 Run cargo fmt --all, cargo fmt --all -- --check, cargo check --workspace --locked, cargo clippy --workspace --all-targets --locked -- -D warnings and cargo test --workspace --locked; resolve failures and report the resulting offline evidence and any intentionally ignored external-service tests.
- [x] 5.2 Run cargo run -p agent360-echo-agent --bin agent360 --locked -- demo "Hello, Agent360" and existing offline GTM/workflow help smoke commands; verify successful demo lifecycle/output and no real provider credentials or calls.
- [x] 5.3 Run openspec validate --all --strict --json --no-interactive and inspect the final diff; verify all requirements have offline evidence, only intended files changed, no credentials entered artifacts, and no commit/push/live call occurred.

## Workflow follow-up

- Review the proposal before explicitly requesting implementation.
- Sync/archive through the normal OpenSpec workflow after implementation and acceptance; keep the independent platform-foundation live Slack task unchanged.
- Perform any paid live model acceptance only under separate explicit authorization, recording models and API versions actually tested.

## 6. Authorized reasoning configuration addition

- [x] 6.1 Add shared optional reasoning effort and distinct thinking mode/level/budget with model-specific capability discovery; verify core serialization, common-interface access and omission defaults in tests.
- [x] 6.2 Map native OpenAI effort, Anthropic effort/thinking and Gemini thinking config using official documented profiles; verify offline wire assertions and reject unknown profiles, unsupported settings, invalid budgets and incompatible sampling/forced tools before HTTP.
- [x] 6.3 Document exact supported inference controls, conservative model profiles and model-dependent meaning in docs/PROVIDERS.md; verify OpenSpec artifacts, tests and documented behavior agree and no private thinking is exposed as final text.

## 7. Authorized low-cost Gemini follow-up

- [x] 7.1 Verify official stable model availability, tool support and current pricing; document the selected Gemini Flash-Lite model and retirement schedule with source links.
- [x] 7.2 Wire typed Gemini provider/model/key settings into GTM/HR registration and Compose API defaults, preserving explicit fixture mode and Echo; verify registration options, model overrides, missing-key preflight and credential-safe CLI listing without live calls.
- [x] 7.3 Update generated environment templates and setup documentation, then run formatting, locked workspace check, strict Clippy, offline workspace tests, Echo/help smoke checks and strict OpenSpec validation; report any external-service exclusions.

## 8. Authorized main-agent progress follow-up

- [x] 8.1 Add safe common lifecycle events and optional invocation observers, propagate them through default/owned/function agents and enqueued workflow execution; verify ordered model/tool/failure events exclude sensitive payloads and preserve final results.
- [x] 8.2 Render one persisted Slack status placeholder with in-place progress and final/failure updates using existing permissions and delivery retry semantics; verify protocol fixtures cover coalescing, duplicate delivery, rate limits, terminal cleanup and observational failure.
- [x] 8.3 Expose bounded live SSE status frames separately from existing execution/final frames; verify status arrives before a blocked model completes, sequence order, overflow notification and scoped replay behavior.
- [x] 8.4 Document surface behavior and limits, run formatting, locked workspace check, strict Clippy, workspace tests, Echo/help and strict OpenSpec validation, then rebuild only the relevant Compose API without sending synthetic Slack messages.

## 9. Authorized native surface indicators

- [x] 9.1 Render shared lifecycle events as native Slack thinking status, terminal CLI status and explicit web SSE activity; keep answers separate, preserve legacy persisted Slack status records, and verify coalescing, failures, clearing and retries offline.
- [x] 9.2 Generate current Slack Agent-view manifests with only required permissions and supported events; verify authorized endpoint output and update surface documentation/specifications.
- [x] 9.3 Run required Rust/OpenSpec checks, rebuild the Compose API preserving sender mappings, fetch its manifest endpoint and apply that output in the installed Slack app; report any required permission approval or live UI limitation.
