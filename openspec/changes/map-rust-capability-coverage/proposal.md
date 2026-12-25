# Agent360 capability coverage and durable Rust execution

## Why

A workflow checkpoint, an agent turn and a client stream have different failure boundaries. Without explicit contracts and evidence, it is easy to mistake one working path for support across a whole framework.

## What Changes

- Inventory the Mastra reference by canonical URL, API name and surface. Separate guides, provider catalogs and integration packages from API entries.
- Map those surfaces to Agent360 ownership, observed evidence, open gaps and acceptance tests. Design for behavioral coverage in Rust without a Mastra runtime dependency.
- Propose independent contracts for persistent agent turns, cursor-based observation and adapter evidence. Keep the existing direct execution path available.
- Use the remaining families as a sequenced design backlog. Future work on each family needs a matching scoped change before code edits.

## Capabilities

### New Capabilities

- `durable-agent-turns` records recoverable model and tool boundaries inside a hosted agent run.
- `execution-event-cursors` separates resumable observation from commands that can cause work.
- `adapter-conformance` binds capability claims to versioned, tested operations and explicit limitations.

### Modified Capabilities

None in this proposal. Existing graph recovery, cancellation, provider and SDK contracts remain in force.

## Impact

Current deliverables are a research inventory and an active proposal. No implementation, migration, dependency, service change or commitment to a vendor is included. Future implementation spans core contracts, application execution, runtime, storage, provider adapters, SDK, transports and Studio. Review the evidence map before choosing a first vertical slice.
