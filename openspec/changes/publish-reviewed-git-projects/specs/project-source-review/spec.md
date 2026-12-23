# Spec Delta

## Purpose

Give local, self-hosted and managed Studio users the same reviewable Git project for executable steps, workflows, prompts and portable settings.

## ADDED Requirements

### Requirement: Explicit project authority
A linked project SHALL identify its tenant, project, application, repository, subdirectory and protected branch. Git SHALL be the sole durable source of project definitions. Studio SHALL distinguish draft, proposed, merged and deployed states. Runtime storage SHALL preserve drafts, snapshots, history and audit without independently overriding reviewed definitions.

#### Scenario: Adopt an existing application
- **WHEN** the effective database configuration differs from the selected commit
- **THEN** Studio lists authorized differences and blocks cutover until each is reconciled through review or explicitly discarded and the reviewed release matches the selected configuration

#### Scenario: Prevent competing writers
- **WHEN** a linked client attempts direct database publication, direct restore or startup with a conflicting override
- **THEN** the server rejects the change, retains the active release and offers a source review path to authorized editors

#### Scenario: Preserve unlinked behavior
- **WHEN** an existing project has not completed migration
- **THEN** its database publication and opt-in local source sync remain available under current permissions and its releases are not labeled Git-verified

### Requirement: Equivalent project edits
Studio SHALL produce the same project-relative changes for the same authorized edits against the same base across deployment modes. Rust owns executable step logic and workflow topology. Prompts and portable typed settings SHALL use project-declared source files. Draft save alone SHALL have no source or runtime effects.

#### Scenario: Confirm a local change
- **WHEN** a local editor confirms a reviewed multi-file change
- **THEN** the intended changes appear in the working tree with unrelated edits and staging preserved, without automatic commit, push, build or activation

#### Scenario: Shared or unmapped source
- **WHEN** a change affects a file shared by multiple registrations or lacks a safe mapping
- **THEN** Studio discloses authorized affected registrations and requires permission for every affected resource, blocking writes when coverage or access is incomplete

#### Scenario: Review a remote change
- **WHEN** an authorized self-hosted or managed editor submits a proposal
- **THEN** the service writes only the confirmed changes to a scoped review branch, opens or updates a review against the protected destination, and returns its identity and full commit without changing production

#### Scenario: Pull and return changes
- **WHEN** a developer pulls the merged review into a clean checkout and later merges an independently reviewed code change
- **THEN** ordinary Git supplies all project changes without a database export and Studio can refresh to the new source while identifying the separately deployed revision

### Requirement: Conflict-safe review
The system SHALL bind confirmation to the exact base commit, affected file versions, draft revision and destination. It SHALL reject stale or partial writes, preserve drafts and require renewed review after changed content.

#### Scenario: Concurrent modification
- **WHEN** the local index, target file, draft, branch head or mapping changes after preview
- **THEN** Studio reports a scoped conflict, preserves concurrent work, and requires a fresh comparison before applying the edit

#### Scenario: Interrupted remote submission
- **WHEN** the branch write succeeds but the review response is lost
- **THEN** retry reconciles the existing proposal without duplicate commits, duplicate reviews, force pushes or activation

### Requirement: Repository and secret isolation
The service SHALL independently authorize source read, file edit, branch submission, review and publication within tenant, repository, path and environment boundaries. Only approved public inputs and secret references MAY enter project changes. The service SHALL exclude secret values, credentials and runtime payloads from proposed files, captured diffs, review metadata, diagnostics and audit.

#### Scenario: Reject unsafe changes
- **WHEN** a request crosses tenants, targets an unapproved ref or path, follows a link outside the project, includes a credential or loses authorization before writing
- **THEN** the operation fails closed without revealing protected contents or creating a new source change

#### Scenario: Restrict executable changes
- **WHEN** a prompt-only editor submits Rust, workflow policy or mapping changes
- **THEN** the server rejects the request before any file or branch write and records a scoped denial without contents
