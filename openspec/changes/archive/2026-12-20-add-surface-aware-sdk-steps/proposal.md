# Proposal

## Why

Studio currently lists registered workflow steps, so a project helper named answer can look like a reusable delivery primitive. SDK-owned messaging steps would let authors choose the audience and delivery intent while the runtime enforces the actual Web or Slack capabilities.

## What Changes

- Ship three typed, versioned definitions and their implementations through agent360-sdk. Applications select and compose them without writing step handlers. Studio marks each **Built-in** and shows availability, constraints and usage.
- **Reply** continues the verified originating conversation with its original visibility. One step handles a direct message or an authorized shared thread.
- Treat **Stream Reply** as a searchable delivery option on Reply. Choose automatic, final-only or required streaming based on actual content, adapter and client capabilities.
- **Notify** opens one new private conversation. **Notify Group** opens separate new private conversations for selected verified recipients. Preserve sender identity, conversation isolation, per-recipient receipts and controlled recovery.
- Normalize text inputs to A2UI 1.0. Every messaging step and streaming variant delivers validated A2UI and independently usable plain text together under one delivery identity. Ship a public converter interface with two replaceable implementations for React Web chat with shadcn/ui and Tailwind CSS and Slack. Consumers control presentation and fallback without requiring a model.
- Keep existing custom steps, implicit chat replies, Slack progress, event replay and notification workflows compatible. Provide offline SDK and Studio acceptance examples for Web and Slack.

## Capabilities

### New Capabilities

- `sdk-messaging-steps` covers SDK ownership, discovery, typed composition, authorized replies, delivery modes and proactive notifications.
- `message-content-rendering` covers shared A2UI validation, conversion, incremental updates, fallback and actions.

### Modified Capabilities

None. The SDK steps opt into a new contract built on existing dispatch, conversation notification and outbound delivery guarantees.

## Impact

Affects SDK exports and graph validation, application catalog and dispatch, runtime checkpoints and fan-out, Web and Slack adapters, scoped administration APIs, Studio Steps and run views, and example documentation. Applications retain responsibility for agent bindings, route policy and transport installation. No Git publishing changes or new messaging provider are required.

The SDK ships React chat with shadcn/ui and Tailwind CSS and Slack Block Kit as selectable converters. Both consume the same A2UI through SurfaceConverter.

Migrate active GTM and HR chat delivery to SDK Reply and name the shared generation step Generate Response. Reuse Notify and Notify Group for the keyed notification example. Return both representations in actual typed results. Keep previous release graphs available for scoped recovery.
