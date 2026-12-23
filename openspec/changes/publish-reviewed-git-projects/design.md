# Design

## Context

Today the application reconciles registered defaults with PostgreSQL and can retain published overrides. Draft publication advances a configuration generation independently of Git. The optional development writer uses studio.bindings.json to review local files and copy selected revisions to source. It requires a separate confirmation and rebuild. Production Studio excludes this writer. A release label and generation alone cannot identify compiled code.

## Goals / Non-Goals

**Goals**

- Make a clean Git checkout sufficient to recover portable definitions. Keep one Rust SDK model and one set of file formats across deployment modes.
- Let reviewers follow a change from draft through integration and activation to each execution, including after a rollback.

**Non-Goals**

- Hosting a Git service, replacing the developer's Git client, executing arbitrary draft code in Studio, moving operational data into Git or promising deterministic model outputs.
- Pinning access rights or resolved secrets in a release. Current authorization, secret rotation and safety controls continue to apply.

## Decisions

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

### Share one change planner

Resolve a server-owned binding from tenant, project and application to provider instance, immutable repository ID, subdirectory, protected ref, allowed paths and policy revision. Scope deployment permissions independently by environment. Browser requests carry logical component IDs, expected base and edits. Never accept an arbitrary filesystem root, repository URL or credentials from a draft.

Extend the existing binding format with typed ownership and edit permissions. Use Markdown for prompts, deterministic JSON for portable settings and Rust for topology and executable handlers. Preserve unrelated formatting, prior edits and line endings. Require developer rights for Rust or policy changes. For shared files enumerate every owner before showing content. Unmapped or ambiguous changes remain drafts with an actionable explanation. Explicitly map new files and show them in review. Never silently save a runtime-only substitute.

Use a common planner for both writers. Bind an expiring plan to actor, scope, base object ID, draft version, mapping revision, affected file hashes and destination. Recheck all inputs at confirmation. Compare base, current and proposed versions, preserve unrelated changes and require new confirmation for a changed plan. Return a conflict with safe metadata and retain the draft. No silent overwrite or automatic merge of competing edits.

- Local development uses an opted-in, loopback-only checkout. Validate real paths, worktree identity, HEAD, index and target contents. Stage replacements in temporary files, journal recovery and restore only unchanged writer-owned outputs after interruption. Leave the Git index untouched. Show new untracked files in Studio's diff. Developers commit, push and pull through Git.
- Self-hosted and managed deployments use a server-side Git adapter with equivalent operations. Read the pinned tree, create a scoped branch and commit only planned paths using an expected-head check. Open a pull or merge request against the protected destination. Record an idempotency key and reconcile branch, commit and review IDs on retries. A partial failure remains pending and cannot activate. Never push to the protected ref or run project hooks in the writer. Keep the production browser bundle free of local filesystem access.

### Enforce trust at each boundary

Check grants on preview, confirmation, branch updates, review, publish, inspection and rollback. Partition temporary workspaces, caches, audit and request keys by tenant and binding. Recheck provider grants on every mutation. Use short-lived server credentials scoped to the authorized installation. A missing capability disables the operation. Validate webhook authenticity, deduplicate deliveries and fetch authoritative provider state independently.

Allow only declared public fields and vetted source paths. Resolve secret references at execution. Exclude environment files, credential-bearing URLs, generated artifacts, runtime data, symlinks and submodule escapes. Inspect content before persistence, remote submission or rendering. Block suspected secrets and unsupported content without recording values. Suppress request bodies, raw Git errors, patches and build logs in telemetry. Audit actor, action, scope, object IDs, policy decision, timestamp and outcome. Content scanning cannot prove arbitrary text is safe, so require trusted source authors and review alongside path and type restrictions.

### Verify the integrated tree

An independent authorized reviewer and required checks must cover the proposed changes. Recheck protected-branch integration and the resulting tree, including squash or merge results. If review coverage cannot be established, require fresh review. Build from a clean checkout of the full integrated object ID with locked dependencies and recorded toolchain. Use isolated workers without deployment credentials, tenant data or runtime secrets. Compile and test the application and validate its registered catalog against reviewed files. Require a build for prompt-only changes too because Rust can embed files at compile time.

A trusted build service binds the repository ID, project path, object format and full commit ID to the exact artifact digest, build identity and canonical non-secret configuration digest. Use an external verified manifest to avoid embedding an artifact's own digest in its bytes. Store an immutable release ID and configuration revision referencing that manifest and snapshot. Ref names, tags and user-supplied labels are display hints only. Keep builds and manifests immutable and retain all artifacts needed for pending runs and eligible rollback targets.

### Admit and recover by release

Prepare the candidate separately. Verify the manifest, actual artifact, scoped configuration, storage compatibility and readiness before switching the environment pointer with an expected predecessor check. Record activation and audit together. A failed rollout leaves the old release available. Workers verify their release against the admission decision, including for queues, schedules and webhooks. An advanced branch is pending work. An artifact or configuration mismatch removes the affected worker from admission.

Atomically capture the release and configuration revision at root admission. Propagate that identity through calls, fan-out, approvals, retries and recovery. Route continuations to compatible retained workers or block with an explicit reason. A deliberate rerun on a newer release creates a separate linked root. Expose the immutable tuple through authorized API, CLI and Studio views. Correlate traces using scoped release and run IDs without high-cardinality metric labels.

For local builds record the original HEAD and dirty state of relevant staged, unstaged and untracked inputs at build time. Include workspace dependencies and lockfiles. Record the actual binary digest and effective configuration revision at launch. Mark missing, inconsistent or unverifiable evidence unknown and explicitly distinguish a later checkout change. Store no dirty patch or local absolute path. Dirty and unknown builds are local-only and cannot be promoted.

### Roll back by activation

Validate retained release eligibility, current authorization, configuration availability and schema compatibility. Create a new audited activation of the old artifact and snapshot under the same concurrency guard. Preserve Git and historical execution records. A permanent source reversal follows a reviewed revert through the normal pipeline. Never undo migrations or replay external effects as a side effect of rollback.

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
