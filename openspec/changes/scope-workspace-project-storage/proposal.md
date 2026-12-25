# Workspace selection and storage

## Why

One repository may contain several independent SDK projects. Selecting one must never resolve another project's credentials, files or data.

## What Changes

- Use a common authorized inventory for CLI and Studio. Exercise GTM Agents and Coding Agents in one disposable monorepo.
- Require each named storage module to define its policy and build its runtime adapter using the public SDK and authorized environment bindings. Preserve host-supplied stores through explicit validation and reuse.
- Bind each agent's memory component and other consumers to their declared store roles. Verify isolation, durability, retention, lifecycle and migration requirements before admitting work.
- Resolve one typed project declaration per root. Bind application-owned data tables, per-job runtime workspaces and sandbox policies to scoped resources. Exercise the optional GTM qualification report with synthetic data.

## Capabilities

### New Capabilities

- `workspace-project-storage` — Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

SDK storage factories, agent memory bindings, GTM startup, launcher lifecycle, CLI, Studio picker, storage editor and isolation fixtures. The SDK component change defines independent typed exports. This change connects them to the selected environment.

**Depends on** — [SDK component sources](../archive/2026-12-25-standardize-sdk-component-sources/proposal.md)
