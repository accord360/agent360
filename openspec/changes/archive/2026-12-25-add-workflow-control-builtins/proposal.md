# Proposal

## Why

Authors currently assemble routing, loops and joins from lower-level graph transitions. An operator inspecting the graph needs to see which condition selected a path, how an iteration progressed and when parallel work is safe to consume. A daily digest must never be sent with missing branch results.

## What Changes

- Expose four versioned SDK workflow built-ins in Studio. Conditional evaluates If and ordered Elif (Else If) branches before Else. Switch compares one selector to explicit cases and requires Default.
- Iterator processes a bounded collection with stable item identities and returns results in input order.
- Collect waits for all required parallel branches and returns their results keyed by step name. A terminal branch failure fails the workflow after applicable retries. No partial output or downstream step runs.
- Reuse existing graph checkpoints, retry policies, cancellation and approvals. Preserve the behavior and identity of existing transitions and historical runs.
- Provide SDK examples, Studio configuration and run inspection, and offline acceptance tests. Keep messaging definitions separate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workflow-graphs` gains SDK-owned control steps, explicit decision and recovery semantics, and Studio discovery, authoring and inspection.

## Impact

Affects SDK graph construction, runtime validation and execution, application registration, API contracts, Studio and documentation. No messaging delivery changes or new external services are required.
