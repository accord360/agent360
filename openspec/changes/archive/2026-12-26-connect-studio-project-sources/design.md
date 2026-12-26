# Design

## Context

[Studio sessions](../../../../apps/studio-web/tests/connections.test.ts) cover selecting a running server and isolating stale replies. [Project bindings](../../../../apps/studio-web/src/api/project-bindings.server.ts) read a preconfigured file map. Neither establishes a portable repository connection. Reuse [workspace discovery](../2026-12-25-scope-workspace-project-storage/design.md) to choose an SDK project from an authorized tree.

## Goals / Non-Goals

Give customers one connection flow and one public extension point for their own Git services. Keep provider credentials and executable extensions on trusted hosts. The [local writer](../2026-12-25-edit-studio-projects-locally/design.md) and [remote review service](../2026-12-26-submit-studio-git-reviews/design.md) own mutations. Branch protection, CI and activation remain separate. No built-in cloud account is required for local or customer-operated repositories.

## Decisions

### Public SDK contract

Expose a provider-neutral, versioned Rust trait through the SDK. The following names are illustrative. Use public SDK types for inputs, results and errors. Ship a host registration API, provider author guide, external example crate and reusable offline conformance suite.

| Operation | Contract |
| --- | --- |
| Describe | Stable provider key, contract version, label and supported capabilities. Host registration supplies an authorized instance and installation, separate from repository identity. |
| Authorize | Resolve a host-managed grant for a principal and installation, expire or revoke it. A provider can use its own authentication service. Expose only opaque connection handles and safe status. |
| Discover | List permitted repositories and refs with opaque pagination cursors. Support direct authorized lookup by repository locator. Resolve the locator on the configured provider instance. |
| Resolve | Map repository identity and ref to a full Git object ID and object format. Distinguish detached, missing and stale revisions. |
| Read | List tree entries and read bounded regular files at the pinned commit under the selected root. Return object identity and safe file metadata. Never execute checkout hooks or project code. |
| Refresh and disconnect | Revalidate grants, installation, repository identity, commit and mapping revision. Invalidate outstanding requests and confirmations when context changes. |

Keep the read contract small. Optional review capabilities use a separate extension implemented alongside the provider and consumed by the remote review change. The same host registry exposes optional expected-head updates, review reconciliation and event verification. Local apply uses the separately authorized checkout writer. An adapter that cannot prove an operation lacks that capability. Never route an unsupported operation to a more privileged built-in adapter.

Use typed errors for denied, missing, stale, unsupported, throttled and unavailable outcomes. Bound calls, result sizes, pagination and retries. Redact third-party errors. Use cancellation and discard late results from obsolete sessions. Publish compatibility rules for new optional capabilities and reject unsupported contract versions without guessing.

### Trust and registration

Use the same contract for the GitHub, Bitbucket and Azure Repos adapters and a customer-supplied implementation. Keep provider-specific API calls and authentication flows inside adapters. No UI switch on vendor names. A private Git host can implement discovery through an installation inventory and pinned Git reads even without pull requests. Accept explicit host and installation allowlists. Never load adapters from repository code, browser input or workspace manifests. On Agent360 Platform, a platform-approved installation or customer-operated connector hosts the adapter. Customer-supplied code does not execute in the shared Studio service.

Scope grants, caches and cursors by tenant, provider instance, installation, principal, repository and pinned revision. Verify all requested paths independently of the source map. Refuse traversal, unsafe links, credential-bearing URLs, unauthorized redirects and unapproved endpoints. A repository rename can retain its verified stable ID. A replacement repository at the same URL requires a new binding. A local checkout without a remote receives only a host-scoped checkout identity. Require explicit verification before treating it as the same repository as a hosted binding.

### Connect project in Studio

1. Choose Local folder or Hosted Git. Local access requires an explicitly enabled trusted development resolver. The local CLI or host grants access to a selected directory. Studio exchanges a short-lived handle, never arbitrary browser-supplied paths. A hosted Studio instance cannot browse a laptop or server filesystem by default.
2. For Hosted Git, choose the registered provider instance and installation, authorize access, then browse or identify a repository. Resolve the ref and pin the commit. Use the same flow on local Studio and Agent360 Platform, without requiring a developer clone.
3. Read the workspace manifest at the pinned revision, validate roots and let the user select one authorized project. A single-project checkout remains supported. Reuse CLI resolution and the existing project source map. Read discovery metadata only. A runtime connection is optional for source browsing.
4. Display the selected repository, ref, short commit with full ID available, project directory and access mode. Show deployed revision separately when a compatible runtime is attached. Keep source permissions independent of execution rights. A different deployed commit is a visible difference, while a different repository identity blocks combined operations.
5. Issue a scoped binding for the shared planner. Refresh detects a changed base and requires renewed review. Disconnect drops cached authorization and invalidates outstanding results. Keep drafts subject to their original access controls.

### Discover a project without executing it

Read the selected root's workspace metadata and `src/agent360_src/project.rs` as bounded repository objects through the provider interface. Record project path, entry path, commit and object identity. A legacy project may retain its existing connection with limited discovery. Never run Cargo, macros, hooks, loaders or code in a repository to construct the tree. Never deserialize credentials from a project.

A connection can show a permitted file tree and a labeled source index from the selected revision. Only separately verified build evidence matching the repository, commit, root, application and index may describe a verified component graph. If evidence is missing or stale, label the source view unverified, retain authorized browsing and block operations requiring trusted ownership. A connected deployment supplies a separate active view. Recheck the declaration, ownership and all source grants before handing off a plan. The same rules apply to a local dirty checkout, which must expose its divergence from the recorded base.

Recognize the public table, workspace and sandbox definitions in verified inventories. A project connection carries no table session, mounted directory, job grant or artifact access. Keep repository workspace selection and per-run workspaces separately labeled.

## Risks / Trade-offs

Provider implementations differ by product, deployment and API version. Publish a support matrix per tested variant. Fixture coverage alone cannot establish live support. Keep a read-only path when the provider lacks review features. Repository connection grants no permission to build or run code.

## Migration Plan

Retain existing named harness sessions and read-only Compose discovery. Register the local resolver and hosted providers explicitly. Introduce the provider interface and independent sample first, then run identical acceptance tests on each built-in adapter. Removing an installation disables new access without deleting drafts or changing active deployments.
