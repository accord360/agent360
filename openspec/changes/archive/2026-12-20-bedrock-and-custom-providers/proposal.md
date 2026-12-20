# Proposal

## Why

Developers need a supported Bedrock integration and a short path from an existing
model client to an Agent360 agent. Adding a built-in for every gateway would
duplicate protocol handling and couple application choices to library releases.

## What Changes

- Add Bedrock Runtime Chat Completions alongside OpenAI, Anthropic and Gemini.
  Keep Echo as the deterministic test fixture.
- Let applications name a compatible Chat Completions endpoint and provide its
  credentials and transport settings. Document OpenRouter and Vercel AI Gateway
  as examples.
- Wrap a synchronous Rust callback with request, capability, response and
  cancellation checks. Preserve direct implementations of `ModelProvider`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `model-providers` gains Bedrock API-key support and two ways for developers to
  register their own providers through existing application APIs.

## Impact

The change affects `packages/providers`, its offline protocol tests, the README
and provider guide. Existing constructors, runtime, storage and SDK registration
remain compatible. No new dependency or credential is required for offline use.
This proposal records an implementation already in the working tree. Review
and verification of that work precede archival.
