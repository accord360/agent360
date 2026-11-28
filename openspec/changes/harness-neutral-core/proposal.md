# Proposal

## Why

Developers need to use either the Agent360 harness or an independently authored
harness with the same public model/tool APIs and runtime lifecycle. Today typed
tools live in the SDK, and the runtime directly depends on the default harness.

## What Changes

- **BREAKING**: replace `agent360-contracts` with `agent360-core`, adding the
  existing typed-tool helper and a small synchronous `Executor` contract.
- Move `Agent` configuration into the default harness, which implements the seam
  using a bound provider and tool set. Keep SDK authoring imports as a facade.
- **BREAKING**: runtime accepts an executor and input rather than default-agent,
  provider and tool parameters. Preserve run records, errors and lifecycle events.
- Demonstrate an independent harness using core contracts and the same adapters,
  directly and through runtime. Preserve the CLI echo demo.

## Capabilities

### New Capabilities

- `harness-execution`: shared synchronous foundation for first-party and custom
  harnesses, typed tool validation and runtime execution recording.

### Modified Capabilities

None; there are no existing accepted capability specs.

## Impact

Six reusable packages remain, plus the three existing app packages. All consumers
migrate to core; no compatibility shim for the unpublished contracts crate is
added. No external dependencies are introduced. Async execution, streaming,
durability, approvals, workflows and full provider support remain out of scope.
