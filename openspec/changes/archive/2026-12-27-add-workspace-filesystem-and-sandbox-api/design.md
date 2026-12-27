# Design

## Context

A mounted Lease already owns partitions, grants and quotas. Project declarations select workspace and sandbox descriptors independently.

## Goals / Non-Goals

Give callers a single scoped runtime object with optional execution. Keep the application Workspace identifier and existing mounted APIs compatible. No implicit shell, backend or mount.

## Decisions

Borrow the lease and scope for the session lifetime. Bind the reviewed sandbox descriptor, provider and receipt store explicitly. Delegate to Lease and Job so a cached handle cannot bypass revocation. Require separate approvals for mutations and execution, including staged output.

## Risks / Trade-offs

The host must supply a trusted scope and consent policy. Retain explicit operation IDs for replay. Show the direct API and the longer staged export path in tests.
Inject a borrowed workspace into agent handlers from project-owned runtime bindings. Derive scope from invocation identity, enforce declared access and require host approval before launch.
GTM and HR expose an explicit draft word-count request. Bind the local executable only for that request and keep reporting separate.
Expand the managed workspace into reviewed resources at project assembly, resolve per-agent permissions without sharing leases, and resolve identity only on execution.
A Workspace literal compiles through the existing checked workspace and sandbox registration. The SDK keeps host bindings out of source metadata.
Use inline workspace literals owned by project.rs with custom policy implementations in workspace modules. This supersedes the earlier placement of full definitions in separate modules. Resolve agent tokens only on explicit trusted host requests.
