# Proposal

## Why

Teams repeatedly write wrappers for summaries, extraction, replies and approved workspace operations. A portable SDK library should make those entries easy to discover and deliberately select.

## What Changes

- Ship a documented opt-in selection of functions, agents, tool and step presets, and composed workflows. Include representative optional Connected App and MCP server definitions through the same public builders as custom integrations.
- Cover summarization and extraction agents, typed extraction into a supplied schema, group notification, reply, recall and scoped workspace operations.
- Route every selected entry through the custom component validation, permission and receipt paths. Installation and listing have no effects. No preset can supply a shared connection or inherit one from a caller. Registering definitions never activates an integration, starts a server, connects an account or grants access.

- Make GTM's project.rs the auditable selection point for each SDK preset and project-local definition. No implicit selection by workflow scan or macro expansion.

- Include an opt-in SDK Slack Message channel event preset alongside built-in Reply.

## Capabilities

### New Capabilities

- `sdk-builtins` — Provide first-party reusable definitions that applications explicitly configure and register.

### Modified Capabilities

## Impact

Depends on `compose-callable-bindings`. Extends SDK exports and offline examples, reusing messaging, memory and workspace primitives. It adds no default provider or connection.
