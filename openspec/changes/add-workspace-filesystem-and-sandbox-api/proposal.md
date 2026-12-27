# Proposal

## Why

Workspace callers repeat the scope for every file operation and separately assemble execution calls. One session can carry those bindings for an entire invocation.

## What Changes

- Expose filesystem and optional sandbox APIs from one scoped SDK workspace.
- Preserve project registration, file review, job consent, receipts and existing low-level APIs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-workspaces` adds scoped runtime access to files and commands.

## Impact

Affects the Rust SDK, mounted adapters, file tool integration, SDK tests and authoring documentation. No new provider or persistent format is needed.
