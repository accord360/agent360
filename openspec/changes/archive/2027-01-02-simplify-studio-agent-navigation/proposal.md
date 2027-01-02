# Proposal

## Why

The agent workbench repeats navigation hierarchy across a short list of destinations. Prompt review already belongs in Instructions, while mapped Rust files need a deliberate developer entry that respects the current checkout.

## What Changes

- Replace Configure, Evaluate and Govern with one flat row and a compact, labeled selector. Make the current destination and keyboard focus distinct in both themes.
- Remove Source from agent navigation only. Retain Versions, Where used, direct Playground access and every other eligible destination.
- Keep prompt review in Instructions. Offer mapped developer review from Settings and redirect contextual actions and old Source links to permitted destinations.
- Preserve authorization, draft guards, review, deployment and rollback. Keep other component types unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `studio-configuration` — simplify agent navigation and preserve contextual access to source.

## Impact

Studio Web navigation, agent shell, composition actions, source entry points, documentation and tests. No gateway, permission, runtime, storage or deployment protocol changes.

This follows the implemented, unarchived `improve-studio-agent-interface` worktree. This proposal supersedes its grouping and standalone agent Source destination only. The earlier change stays intact.
