# Portable releases and enterprise operations

## Context

Pinned execution plans and scoped identity. Consume reviewed artifact provenance from publish-reviewed-git-projects without taking over Git review.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [migration](specs/compatibility-reports/spec.md) | [Existing compatibility inventory](../../../../docs/API-EXPORTS.md) | `Compatibility::check(SourceVersion, TargetVersion) -> Report` |
| [release](specs/release-routing/spec.md) | [Local Compose packaging and configuration revisions](../../../../packages/application/src/catalog.rs) | `ReleaseManager::promote(ArtifactId, Environment) -> Deployment` |
| [cloud](specs/managed-environments/spec.md) | [Portable application is a product goal](../../../../docs/PRODUCT.md) | `ControlPlane::provision(Tenant, Region) -> Environment` |
| [enterprise](specs/installation-governance/spec.md) | [Local identity foundation](../../../../packages/application/src/identity.rs) | `Fleet::apply(PolicyRevision, Installation) -> AuditReceipt` |

## Goals / Non-Goals

A project must be promotable and recoverable across environments without silently changing the behavior of active runs. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Separate immutable release identity from environment routing. Resolve policy locally from authenticated revisions and retain compatible readers until pinned work drains.

Consume a reviewed artifact digest and compatibility report during promotion. Resolve the environment route once per admission and keep former artifacts readable for rollback. Rehearse isolated restore with synthetic tenants before adding federation. Managed provisioning is optional. No choice of cloud, identity provider or minimum offline lifetime is implied.

First end-to-end fixture — when an operator restores an authorized backup into an isolated target, the restored application can read its pinned definitions and no other tenant can access them.

## Risks / Trade-offs

Disconnected hosts can miss revocations. Limit offline authority by expiry and fail closed on expired grants.
