# Design

## Context

The application registers synchronous ModelProvider objects. The existing OpenAI
adapter already handles tool correlation, response classification and bounded
HTTP transport. Provider identity also scopes errors and continuation data.

## Goals / Non-Goals

Support four built-in services and application-owned providers through the same
registration APIs. Keep credentials outside model requests. Exclude SigV4,
Converse, streaming, automatic discovery and new gateway-specific adapters.

## Decisions

- BedrockProvider selects the commercial regional Bedrock Runtime API root.
  It shares Chat Completions encoding and decoding with OpenAiProvider. Keep
  the existing native clients to preserve signed thinking data and transport
  limits without adding a general-purpose client dependency.
- OpenAiProvider::compatible accepts an explicit static ID, ApiKey and
  TransportConfig. Use the custom identity throughout. Keep OpenAI-specific
  reasoning profiles and the explicit choice count confined to native OpenAI.
- provider_fn takes a ProviderDescriptor and a thread-safe synchronous closure.
  Validate both sides of the call and check execution control before and after
  client work. The callback owns error sanitization, timeouts and interruption
  during the call. Direct ModelProvider implementations remain available for
  protocols requiring different capability profiles or extensions.

## Risks / Trade-offs

A compatible endpoint can support fewer options than the common protocol.
Reject unsupported reasoning settings and document model-dependent features.
An alternate host receives its configured key. Require trusted host configuration
and retain HTTPS, redirect restrictions and response limits. Region input must
stay within a single DNS label.

## Migration Plan

Existing applications need no migration. Consumers opt in by registering an
adapter. To roll back, restore the previous registration and model ID together.
Use offline protocol tests for acceptance. A live model call requires separate
credentials and may incur charges.

## Open Questions

None for the current scope.
