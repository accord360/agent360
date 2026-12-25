# Controlled skills, workspaces and interactive tools

## Why

Agents handling files, audio or interactive sessions need revocable authority and bounded resource consumption.

## What Changes

- Bind instructions and resources to content hashes and intersect declared capabilities with grants.
- Restrict artifact handles to authorized namespaces, mount modes and resource lifetimes.
- Enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs.
- Partition cookies and sessions per run and check approval for external effects.
- Require recording permission and bound capture, synthesis and playback queues by session.
- Present a proposed patch against a pinned workspace revision and require explicit review before writing.

## Capabilities

### New Capabilities

- `skill-resources` — Pinned skill activation.
- `agent-workspaces` — Isolated artifact access.
- `sandbox-execution` — Bounded isolated jobs.
- `browser-sessions` — Isolated browser actions.
- `voice-sessions` — Interruptible audio sessions.
- `reviewed-patches` — Review-bound code changes.

### Modified Capabilities

None.

## Impact

Agent effect policies and scoped grants. Require workspace isolation before sandbox-backed coding.

Affected boundaries include `packages/sdk/src/authoring.rs`, `apps/studio-web/src/api/source-sync.server.ts`, `packages/application/src/tasks.rs`, `packages/core/src/model.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
