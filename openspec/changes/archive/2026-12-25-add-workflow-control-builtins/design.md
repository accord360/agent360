# Design

## Context

The Rust graph runtime already persists decisions and step outputs. Route chooses a target, ForEach bounds item execution, and Parallel joins a map keyed by branch labels. The SDK and Studio need named control operations that preserve existing execution paths.

## Goals / Non-Goals

Expose four reusable, discoverable controls and make their decisions inspectable. Keep existing low-level transitions compatible. Messaging, scheduling, arbitrary script execution and partial-success joins are outside this change.

## Decisions

### Public graph API and Studio

Propose version 1 identities `sdk.conditional`, `sdk.switch`, `sdk.iterator` and `sdk.collect`. Use graph builders for these multi-edge operations. Existing typed business steps supply data, predicates and branch work. The application registers definitions once and exposes permitted placements through the existing catalog. Validate step references, graph budgets and compatible contracts in the SDK and server. Keep executable code in compiled handlers. Studio edits structured placement data and references to approved bindings.

Use the same Steps list, grid, filters, keyboard interaction and usage links as other built-ins. Show If, ordered Else If rows with accessible reorder controls, and a fixed Else. Switch offers typed case rows and a fixed Default. Iterator exposes collection, body, continuation and concurrency bound. Collect shows the required inputs and a read-only output-key preview. Mark the chosen edge, item counts, pending approvals and failed branches in the run view. Restrict details to the viewer’s grants.

### Decisions and replay

Lower Conditional and Switch to existing Route machinery with explicit edge identities. Evaluate pure predicates in declaration order and stop after the first match. Switch supports a declared scalar type with exact equality and no coercion. Reject malformed values rather than selecting a fallback on error. Checkpoint the selected edge and destination before starting target work. A crash before persistence may repeat pure evaluation. After persistence, reuse the recorded choice even after an application update. Preserve the release, configuration, caller and execution scope. Revalidate permissions on resume.

### Iterator

Reuse ForEach list execution with bounded concurrency, input-order results and strict failure. Pin the collection and use stable parent path, step ID and item index for checkpoints. Reject excess work before starting the body. Empty input returns an empty list. Resume pending items without duplicating completed effects. Stop scheduling on terminal failure or cancellation and retain the original failure for inspection.

### Collect

Use the existing Parallel barrier and durable branch paths. Keep branch labels for legacy joins. Collect requires a single fork with unique branch entry step IDs. For a multi-step branch its entry step name identifies the branch's final value. Reject ambiguous keys, bypass paths and non-join placements. Map each branch label to its step ID using the pinned fork definition. Defer the join while any branch awaits approval, reconciliation or an allowed retry. Retry only eligible work under existing policy. On terminal failure, fail the workflow and retain diagnostics without emitting a partial map or scheduling downstream effects. Preserve confirmed sibling effects and never retry an uncertain send blindly.

### Worked examples

- Conditional routes an urgent case to escalation, Else If the account is premium to priority support, Else to the regular queue. Urgent premium cases select escalation once.
- Switch selects onboarding for a new account, renewal for an existing account and Default for any other valid status.
- Iterator enriches each lead in an ordered list with concurrency two. The second lead may finish first and still occupies the second output slot.
- A Sales digest forks to steps `pipeline` and `renewals`. Collect returns `{"pipeline":12,"renewals":3}` even when renewals finishes first. The workflow formats and delivers only after both succeed. A failed pipeline query exhausts its configured retries and blocks delivery.

## Risks / Trade-offs

Changing edge order can alter future routing. Require a new published graph version for changed order or names and retain older plans for recovery. Large lists and joins can exceed storage limits. Validate budgets up front and enforce output bounds. Strict failure can leave completed effects on other branches. Prefer read-only branch work and place irreversible delivery after Collect.
