# Portable releases and enterprise operations

## Why

A project must be promotable and recoverable across environments without silently changing the behavior of active runs.

## What Changes

- Classify source and target operations as verified, replaced, unsupported or unknown with version-specific evidence.
- Promote immutable artifact identities between environments and route new admissions independently of active work.
- Provision isolated environments with scoped backup and restore while preserving independent local execution.
- Bind federated subjects to tenant roles and authenticated policy revisions with scoped audit receipts and expiring offline authority.

## Capabilities

### New Capabilities

- `compatibility-reports` — Evidence-based migration reports.
- `release-routing` — Immutable deployment promotion.
- `managed-environments` — Portable environment recovery.
- `installation-governance` — Federated installation policy.

### Modified Capabilities

None.

## Impact

Pinned execution plans and scoped identity. Consume reviewed artifact provenance from publish-reviewed-git-projects without taking over Git review.

Affected boundaries include `docs/API-EXPORTS.md`, `packages/application/src/catalog.rs`, `docs/PRODUCT.md`, `packages/application/src/identity.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
