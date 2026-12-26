# Proposal

## Why

GTM and HR share Gemini defaults through an application-specific Models wrapper. Studio selects raw IDs, which cannot distinguish two configurations of the same model or explain whether an agent can use them.

## What Changes

- Select reusable, independently configured SDK profiles explicitly in project.rs and bind agents by name.
- Validate declared needs against adapter evidence and policy on the server. Return compatible choices and safe explanations to Studio.
- Preserve source review, published settings, pinned executions, live defaults and deterministic fixture behavior during migration.

## Capabilities

### New Capabilities

### Modified Capabilities

- `agent-sdk` gains named profiles, compatibility checks and stable resolution.
- `studio-configuration` gains per-agent profile selection and diagnostics across editing and testing.

## Impact

Core capability metadata, SDK project declarations, application catalog and execution, configuration snapshots, API contracts, Studio and GTM/HR examples are affected. Existing direct Model bindings remain supported. No new providers, routing, credential storage or notification changes.
