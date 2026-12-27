# Design

## Context

The [comparison](../../../docs/mastra/workflow-parity.md) maps gaps G1–G9 to nine additive requirements. The runtime compiles a versioned plan over registered executable tasks. GraphRun persists outcomes and decisions. The durable queue separately supports fenced claims and restricted forks. Its existence alone does not give an arbitrary graph step a wakeup, state schema or replay API.

## Goals / Non-Goals

Keep one portable Rust definition for embedded, hosted and split-worker execution. Preserve subject, scope, plan, effects, grants and original deadlines across every path. Exclude importing arbitrary scripts, a TypeScript API replica, changing the live GTM installation and claiming vendor support from synthetic tests.

## Decisions

1. **Version the graph state contract (G1, G4).** Extend the compiled plan with initial schema, per-placement read/write projections and named reducers. Validate defaults before dispatch. Persist a validated patch with the successful step revision. Parallel branches read one snapshot and merge in declaration order at join. Reject overlapping writes without a reducer. Nested children get explicit projections and return approved fields. First-match routing stays intact. A separate all-match operation records the selection before scheduling and joins only selected keys. Completion order cannot choose the winner.
2. **Use one durable wait protocol (G2, G5).** Store wait kind, schema, path including iteration, question revision, due time and a bounded prompt reference. Accept an answer through an authorized compare-and-swap, recheck current grants and persist readiness for continuation in the same revision. The path and question revision fence duplicate replies. A timer is a persisted due record so sleeping holds no worker. Step retry limits override workflow defaults within the root budget. Permanent and ambiguous failures bypass automatic retry. Publish terminal notifications from committed events with deduplication keys. An observer error never reruns a step.
3. **Project results from committed state (G3).** Derive SDK results, HTTP snapshots and final stream records from the same authorized revision. Report output, early success, waiting, policy stop, cancellation and failure explicitly. Keep private payloads out of telemetry. Tag custom progress as transient and never reconstruct it from the event journal.
4. **Replay into a new lineage (G6).** Resolve an immutable revision and exact nested occurrence, verify plan compatibility and validate overrides. Reuse only prerequisites unaffected by overrides. Reject missing dependencies or an active source. Retain parent identity and original deadline bounds, require fresh authority and deny external effects in forks. In-place rewinds could corrupt the original audit trail.
5. **Keep schedules separate from workflow registration (G7).** Bind each named schedule to a trigger revision, system subject and existing occurrence key. Store the operator flag and schedule configuration as separate fields of one fenced row. Serialize pause and due admission on that revision. Already admitted runs continue. Manual calls stay independent. Publish status and paged history to Studio using the same authorized operations.
6. **Resolve data through registered capabilities (G8, G9).** Validate declarative batches against allowlisted component versions and schema edges before one reviewed publication. Resolve the graph to a pinned plan using the existing registry. Bind a runner version and capability manifest at admission. Require a native and an isolated test adapter to pass the same redelivery, wait and cancellation suite. Live Temporal or Inngest qualification is a distinct deployment decision.

## Compatibility decisions

Use stable control IDs and opaque nested paths. Validate replacement and patch state on every backend. Restrict mapping to declared inputs and prior outputs. Pin handler versions and distinguish pure operations from external effects. Serialize replay admission by destination identity. Separate definition management from execution and make schedule publication distinct from completion. Accept one-off and bounded recurring schedules with explicit timezones. Preserve timing on payload-only edits.

## Risks / Trade-offs

- Unbounded snapshots could grow with each branch. Bound state, events, nested depth, replay retention and batch size. Report expired history explicitly.
- Cross-store races could duplicate continuations. Test interruption before and after each commit and reject unsupported transaction guarantees.
- New replay paths could expose restricted history. Enforce current access on selection, each event and every effect.

## Migration Plan

Deploy readers for the new optional versioned records before enabling writers. Reopen old fixtures with defaults and compare decisions, receipts and identities. Enable each capability per deployment after conformance tests. Roll back by disabling new admissions and draining pinned work on compatible readers. Never translate an unknown revision into a new run. Use only disposable stores for migrations under test.

## Implementation boundaries

The opt-in engine stores an immutable copy of the reachable definitions per run and verifies registered binding contracts and the runner version on continuation. Legacy GraphRun records remain untouched. The native graph bridge treats the full invocation as effectful. A lost acknowledgement blocks automatic replay. The scheduler uses a recorded intent and a deterministic run key for recovery across the schedule and run records.

A host explicitly mounts the router and launches the supervisor. A verified worker discovers due work and checks the recorded subject before execution. The current worker enumerates the application scope and limits dispatches per pass. The HTTP router limits concurrent blocking calls. Host code owns tenant partitioning, retention, immutable release identity, approved publications, progress sanitization and adapter qualification. See the [execution guide](../../../docs/mastra/execution.md) for operational limits and reproduction steps.
