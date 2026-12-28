# Proposal

## Why

Agent360 already runs typed, recoverable workflows. The [workflow comparison](../../../docs/mastra/workflow-parity.md) identifies where callers still need custom orchestration or lack evidence for equivalent behavior, especially across suspension, parallel state updates and replay.

## What Changes

- P0. Establish cross-store conformance tests. Add typed shared state, general step suspension and a unified workflow event and result contract.
- P1. Add opt-in all-match routing, durable timers, bounded workflow retry policies, isolated replay from a selected step and independent schedule controls.
- P2. Permit reviewed declarative graphs over registered components and qualify alternate execution adapters against the native runner. Keep vendor integration conditional on separate evidence.
- Preserve existing first-match decisions, strict joins, grant checks, effect reconciliation and release pins. Leave the archived GTM rollout verification open.

The ten-guide review adds explicit checks for control labels, nested loops, replacement and patch state, snapshot metadata, indexed replies, permission boundaries, concurrent replay, schedule reconciliation and split-worker delivery.

## Capabilities

### New Capabilities

None. Existing capability owners cover the proposed behavior.

### Modified Capabilities

- `workflow-graphs` gains scoped state, all-match branching and reviewed definitions.
- `execution-recovery` gains general waits, timed recovery, retry controls and selected-step replay.
- `execution-event-cursors` gains a workflow event and terminal result contract.
- `event-dispatch` gains independent schedule controls and history.
- `worker-ownership` gains runner qualification and selection.

## Impact

The implementation adds an opt-in Rust workflow engine and scheduling supervisor, versioned records over the existing state store, HTTP observation and Studio schedule controls. Existing workflows remain on their original versions. The reference is [Mastra Workflows](https://mastra.ai/docs/workflows/overview). No JavaScript runtime dependency, live deployment, credential migration or vendor contract is required by this proposal.
