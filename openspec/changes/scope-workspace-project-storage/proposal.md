# Workspace selection and storage

## Why

One repository may contain several independent SDK projects. Selecting one must never resolve another project's credentials, files or data.

## What Changes

- Use a common authorized inventory for CLI and Studio. Exercise GTM Agents and Coding Agents in one disposable monorepo.
- Register per-project storage policy and validate capability, isolation and migration requirements at launch.

## Capabilities

### New Capabilities

- `workspace-project-storage` — Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

SDK storage declarations, launcher, CLI, Studio picker, storage editor and isolation fixtures.

**Depends on** — [SDK component sources](../standardize-sdk-component-sources/proposal.md)
