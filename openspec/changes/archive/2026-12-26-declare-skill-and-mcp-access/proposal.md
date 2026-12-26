# Proposal

## Why

A workflow owner cannot tell from the trigger alone that an attached agent could use a skill which needs Google Calendar through MCP. This hides both required access and the reason for it.

## What Changes

- Register extensible Connected Apps, pinned skills, MCP servers and allowed operations independently. Distinguish each server’s own authentication from all apps required by the server or its tools. Bind them explicitly to workflows and agents. Persist distinct app and server registrations and their scoped many-to-many requirements, including server-wide and tool-specific needs. Keep Git definitions authoritative. Apply the same persistence and dependency validation to SDK examples and project-defined entries.
- Declare service needs on definitions and uses. Compute their transitive requirements, placement paths, minimum scopes and provenance per triggered workflow. Distinguish personal defaults from reviewed shared operations on individual server or downstream app paths.
- Publish the authorized dependency view for SDK, CLI and Studio. Reject unbounded dynamic access and incompatible dependencies.

## Capabilities

### New Capabilities

- `component-dependencies` — Describe transitive services and least-privilege skill and MCP access for any composed application.

### Modified Capabilities

## Impact

Depends on `unify-component-definitions` and `compose-callable-bindings`. Consume `package-sdk-builtins` declarations for end-to-end verification. Extend project validation, versioned manifests and adapter contracts. No credentials are granted here.
