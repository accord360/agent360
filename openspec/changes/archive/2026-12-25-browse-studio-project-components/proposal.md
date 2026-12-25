# Browse project components in Studio

## Why

The GTM example groups components in agent360_src, but operators must
currently visit separate editors to see what the project contains.

## What Changes

- Add a searchable, grouped project browser under the authenticated shell.
- Join authorized catalog entries to the project's declared source bindings.
- Link to existing editors and keep surface management with the owning agent.
- Remove the redundant offline-reply comment in the GTM agent without changing its fixture.

## Capabilities

### New Capabilities

### Modified Capabilities

- `studio-configuration` gains a read-only project component browser.

## Impact

Studio navigation, the server-side catalog projection, Compose metadata,
tests and guides change. Source editing permissions and harness APIs stay unchanged.
