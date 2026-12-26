# Design

## Context

Existing unlinked applications may reconcile database overrides and publish configuration independently. The optional Compose writer supports reviewed local changes for linked projects on the current branch. Production Studio excludes that writer. Verified release activation across environments remains planned.

### Build on the existing SDK and Studio

The [application catalog](../../../packages/application/src/catalog.rs) derives registered definitions, references and source defaults. The [PostgreSQL catalog](../../../packages/storage/src/catalog.rs) stores component versions, edges and configuration generations. Today reconciliation can preserve published overrides. The [release module](../../../packages/application/src/releases.rs) supplies host-verified artifact routing and run pins. Its definition references alone cannot establish repository provenance or provision a worker.

On the current GTM branch, [studio.bindings.json](../../../apps/examples/gtm-agents/studio.bindings.json) and [source metadata](../../../packages/application/src/sources.rs) describe ownership. The [browser](../../../apps/studio-web/src/api/project-components.server.ts) groups multiple kinds, including support records. The [local writer](../../../apps/studio-web/writer/writer.ts) reviews changes for mapped files and supported trigger operations. Other new components may still be browser plans. [Managed Studio](../../../apps/studio-web/src/components/ManagedStudio.tsx) has fixture coverage. The revised project structure and isolated reporting example are acceptance targets.

## Goals / Non-Goals

**Goals**

- Make a clean Git checkout sufficient to recover portable definitions. Keep one Rust SDK model and one set of file formats across deployment modes.
- Let reviewers follow a change from draft through integration and activation to each execution, including after a rollback.

**Non-Goals**

- Hosting a Git service, replacing the developer's Git client, executing arbitrary draft code in Studio, moving operational data into Git or promising deterministic model outputs.
- Pinning access rights or resolved secrets in a release. Current authorization, secret rotation and safety controls continue to apply.

## Decisions

Use the contracts in the preceding changes. This final change owns verification of the integrated tree, migration and end-to-end activation. Git remains authoritative for project definitions. Operational records stay in the runtime stores. See the [implementation order](proposal.md#implementation-order).

### Separate source, review and activation

| State | Authority | What changes |
| --- | --- | --- |
| Draft | Scoped database | Private proposed edits and base revision |
| Local confirmation | Developer working tree | Reviewable unstaged changes |
| Remote submission | Authorized review branch | Proposed commit and review request |
| Integration | Protected Git branch | Canonical project history |
| Build | Trusted isolated worker | Immutable artifact and verified manifest |
| Activation | Environment release pointer | Admission of new runs |
| Execution | Pinned runtime record | Attempts, approvals, traces and outcomes |

Show each state separately in Studio. A linked project's Save creates a draft. Review shows affected components and file diffs. Apply locally and Submit for review are explicit choices appropriate to the host. Publish selects a verified integrated commit. Avoid automatic dual writes to Git and PostgreSQL because an interrupted push cannot participate in a database transaction.

### Connect an SDK project in each environment

Use the [project connection flow](../archive/2026-12-26-connect-studio-project-sources/design.md) to select a local checkout or hosted repository. Source location is independent of the deployment environment. Use the verified project binding and capability checks for local edits or remote review. Require full review and release evidence for activation regardless of the provider.

| Mode | Authoring path | Activation and failure behavior |
| --- | --- | --- |
| Local SDK checkout | Start Studio against a registered project. Resolve the binding from the trusted host. Preview a diff against current files. Apply via the opt-in development writer. | Rebuild and refresh explicitly. Label dirty builds as local. A missing writer leaves a read-only source view. |
| Local Docker Compose | Keep the current read-only binding mount by default. Offer a separate opt-in, authenticated, loopback-only development writer scoped to the selected checkout. | Use the same plan and conflict checks. No writable repository mount in the production web image, Docker socket or public writer endpoint. |
| Self-hosted | Customer-operated repository adapter, build worker, database, credentials and artifact storage. | Operate independently of Agent360-hosted services. Require verified checks and explicit activation for each configured environment. |
| Agent360 Platform | Bind each tenant installation to its authorized repository and project path. A scoped service proposes changes and reconciles reviewed commits. | Use isolated builds and tenant-scoped metadata. Promote a verified release separately per environment. Keep customer runtime payloads and credentials outside the control plane. |

Studio distinguishes the checkout or remote branch tip, the draft base, reviewed commit, built candidate and active release. Refresh after a developer rebuild or a verified repository event. A newer Git tip alone never changes the live catalog. Show when a source change is awaiting build, when a new release is ready and which revision a run used. On conflicting edits preserve the draft and present base, current and proposed values subject to access controls.

### Verify the integrated tree

An independent authorized reviewer and required checks must cover the proposed changes. Recheck protected-branch integration and the resulting tree, including squash or merge results. If review coverage cannot be established, require fresh review. Build from a clean checkout of the full integrated object ID with locked dependencies and recorded toolchain. Use isolated workers without deployment credentials, tenant data or runtime secrets. Compile and test the application and validate its registered catalog against reviewed files. Require a build for prompt-only changes too because Rust can embed files at compile time.

A trusted build service binds the repository ID, project path, object format and full commit ID to the exact artifact digest, build identity and canonical non-secret configuration digest. Use an external verified manifest to avoid embedding an artifact's own digest in its bytes. Store an immutable release ID and configuration revision referencing that manifest and snapshot. Ref names, tags and user-supplied labels are display hints only. Keep builds and manifests immutable and retain all artifacts needed for pending runs and eligible rollback targets.

### Authorize activation against the verified settings

Consume the [settings snapshot](../archive/2026-12-25-derive-settings-from-git/design.md) and [run identity](../archive/2026-12-26-pin-run-release-identity/design.md) contracts. Validate the build, its complete catalog, eligible storage bindings and worker readiness before calling the guarded activation operation. Store the new active release, its snapshot reference and the audit decision atomically. Leave the previous release serving on failure. An approval or merge event alone never activates a deployment.

In a linked project, publication in the existing Studio configuration contract means activation of a verified release. Restore creates a reviewed source change for a permanent revision. Emergency rollback is an authorized activation of a retained release. Unlinked projects retain the existing direct publication and local sync paths.

Use the GTM fixture with a portable call limit of four. Edit the source through Studio to request eight. Confirm that saving, merging and indexing leave the active value at four. Deploy and admit a new run using eight, then resume a previous approval at four. Roll back and verify new admissions use four while existing runs retain their own snapshots. Verify the database contains only the public configuration and secret references, with live state stored separately.

### Prove the reference project and optional report independently

Use the [canonical GTM layout](../archive/2026-12-25-standardize-sdk-component-sources/design.md) and [storage and isolation contracts](../archive/2026-12-25-scope-workspace-project-storage/design.md). Build the default fixture with two agents, eight active workflows and one qualification tool. Check the project declaration, generated ownership, graph and Studio categories against the same verified revision. Retain stable IDs and compare behavior with the existing application. Preserve the prompt-only role, GTM Slack scope, HR Web-only scope, approval history and recovery. A generated index edit alone cannot change the executable inventory.

Build the explicitly enabled reporting variant separately. Require its ninth workflow, both table schemas and compatible workspace and sandbox capabilities. Check permissions, migration status, pending runs and artifact retention before activation. Keep schema operations separate from source approval and activation. Rehearse a compatible migration and a refused incompatible rollback in disposable storage. Exercise an interrupted report with synthetic data and no external services. Re-indexing or rolling back a release must leave business data and receipts intact. A successful fixture run establishes only the tested adapters and modes.

## Risks / Trade-offs

- Review and rebuild add latency. Keep drafts fast and display review, check and deployment progress independently.
- Provider outages can interrupt submission. Persist retry state and keep the last verified runtime serving without falling back to direct publication.
- Old artifacts consume storage. Block collection while runs or rollback references remain, and report unavailable versions explicitly.
- Git contents may contain sensitive data. Limit access to approved files and fail closed when safe rendering or isolation is unavailable.

## Migration Plan

1. Add optional metadata and scoped release records without rewriting old runs. Display missing historical evidence as unknown. Keep current behavior for unlinked projects.
2. Compare a pinned clean checkout with effective catalog values, unpublished drafts and registered mappings. Present authorized differences. Export desired overrides as a reviewed project change or record explicit discard decisions. Preserve original history and draft bases.
3. Build the reviewed commit, compare the candidate snapshot to the agreed state and recheck the active generation before switching authority. Reject stale clients and independent database activation on all replicas. Rebase outstanding drafts explicitly.
4. Abort an incomplete cutover without changing the original authority. After cutover use verified release rollback. A lost repository connection never silently returns the project to database publication.
