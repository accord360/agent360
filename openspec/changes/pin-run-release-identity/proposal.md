# Run identity and rollback

## Why

A release label cannot establish which executable and settings an interrupted run used. Resuming across deployments requires immutable evidence.

## What Changes

- Pin each root and its descendants to a verified artifact and configuration snapshot.
- Detect drift and support audited reactivation of a compatible retained release for future runs.

## Capabilities

### New Capabilities

- `run-release-pins` — A pending approval survives promotion and rollback with the original executable, settings and current authorization.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Host admission, SDK and CLI inspection, workers, Studio traces, release routing and retention.

**Depends on** — [Settings from Git](../derive-settings-from-git/proposal.md)
