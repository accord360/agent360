# local-source-edits Specification

## Purpose

Edit a GTM prompt, inspect the unstaged diff, rebuild, then observe a developer edit in Studio without losing a concurrent draft.

## Requirements

### Requirement: Start Studio over a registered SDK project
Studio SHALL discover the authorized SDK catalog and its project-declared mappings without copying executable definitions into an independent editor format. It SHALL distinguish registered components, source-only changes, draft-only items and the active release. Each operation SHALL require host-advertised capability and current authorization.

#### Scenario: Open a mapped project in Compose
- **WHEN** Studio connects with the default read-only project map
- **THEN** authorized users can browse mapped component identities, registered references and permitted source locations without receiving write access or raw file contents
- **AND** linking a Git project cannot enable direct database publication when the development writer is absent

#### Scenario: Edit GTM instructions from the local Studio
- **WHEN** an authorized developer saves a proposed prompt and confirms Apply locally with a scoped writer
- **THEN** the reviewed Markdown change appears in the existing checkout's Git diff and the index, unrelated files, active configuration and running application remain unchanged
- **AND** after a local rebuild Studio reports the effective prompt and its build state separately from the reviewed deployment

#### Scenario: Change the project outside Studio
- **WHEN** a developer changes a mapped file and refreshes the rebuilt SDK project while a Studio draft targets the previous base
- **THEN** Studio shows the new source, retains the old draft and prevents application until the editor compares and reconfirms against the new base

### Requirement: Visible Git project and source changes
For each new SDK project the component root SHALL be `src/agent360_src/` relative to the project. Studio SHALL show authorized repository identity, project directory, source branch or detached state, base commit, target, environment and deployed revision throughout selection, editing and review. It SHALL bind writes to the verified context and show all affected repository-relative paths and diffs before confirmation.

#### Scenario: Distinguish two applications in one repository
- **WHEN** two project directories register an agent with the same key
- **THEN** Studio shows the selected project's repository and path, including the component root and selected file, and only that project's authorized files are eligible for change
- **AND** switching projects, changing branches or losing source identity invalidates a pending confirmation without moving the draft

#### Scenario: Review code and configuration together
- **WHEN** a visual or Source edit touches a tool definition and settings inside the component root plus registration metadata outside it
- **THEN** Studio shows the same proposed file changes through either editor, distinguishes additions, edits, renames and deletions from pre-existing Git changes, and identifies the separately deployed revision
- **AND** an incomplete or unauthorized diff blocks confirmation without revealing restricted content

#### Scenario: Open a project without verified source
- **WHEN** a new Studio-managed project has no verifiable repository binding or an existing checkout has an unmapped component layout
- **THEN** Studio identifies the missing binding or mapping and blocks linked writes without treating a database definition as canonical

### Requirement: Local project edits
Studio SHALL limit local edits to approved project mappings. Draft save SHALL have no file or runtime effect. Confirmation SHALL apply exactly the reviewed changes to the selected checkout.

#### Scenario: Confirm a local change
- **WHEN** a local editor confirms a reviewed multi-file change
- **THEN** the intended changes appear in the working tree with unrelated edits and staging preserved, without automatic commit, push, build or activation

#### Scenario: Shared or unmapped source
- **WHEN** a change affects a file shared by multiple registrations or lacks a safe mapping
- **THEN** Studio discloses authorized affected registrations and requires permission for every affected resource, blocking writes when coverage or access is incomplete

### Requirement: Conflict-safe review
The system SHALL bind confirmation to the exact base commit, affected file versions, draft revision and destination. It SHALL reject stale or partial writes, preserve drafts and require renewed review after changed content.

#### Scenario: Concurrent modification
- **WHEN** the local index, target file, draft, branch head or mapping changes after preview
- **THEN** Studio reports a scoped conflict, preserves concurrent work, and requires a fresh comparison before applying the edit

### Requirement: Repository and secret isolation
The service SHALL independently authorize source read, file edit, branch submission, review and publication within tenant, repository, path and environment boundaries. Only approved public inputs and secret references MAY enter project changes. The service SHALL exclude secret values, credentials and runtime payloads from proposed files, captured diffs, review metadata, diagnostics and audit.

#### Scenario: Reject unsafe changes
- **WHEN** a request crosses tenants, targets an unapproved ref or path, follows a link outside the project, includes a credential or loses authorization before writing
- **THEN** the operation fails closed without revealing protected contents or creating a new source change

#### Scenario: Restrict executable changes
- **WHEN** a prompt-only editor submits Rust, workflow policy or mapping changes
- **THEN** the server rejects the request before any file or branch write and records a scoped denial without contents

### Requirement: Guard local project boundaries
The local development writer SHALL validate grant, project, index, base and affected files again at confirmation. It SHALL remain absent from production Studio.

#### Scenario: Attempt a local edit without the development writer
- **WHEN** a production Studio client attempts a local write or an unapproved checkout is selected
- **THEN** the request fails before opening project files for writing and the stored draft remains available to its owner

### Requirement: Private connector with independent permissions
Local Studio SHALL access a linked checkout through a private, host-controlled connector. The browser-facing service SHALL have no writable checkout mount, public connector endpoint or access to the container engine. Source discovery and reviewed writes SHALL require distinct permissions. Local write access SHALL be disabled unless the host explicitly authorizes the checkout, project, branch and role.

#### Scenario: Start a normal generated stack
- **WHEN** setup and start run without a local write grant
- **THEN** an authenticated operator can inspect the authorized catalog and any permitted source metadata
- **AND** no browser request, repository setting or read capability can grant checkout writes

#### Scenario: Approve a narrow development role
- **WHEN** a creator has permission to add a new agent on a single branch
- **THEN** the connector can apply that exact reviewed creation on that branch but rejects unrelated Rust edits, another project or a different branch
- **AND** the source process receives no model, Slack, database or harness credentials

### Requirement: Preserve review integrity across connector changes
The connector SHALL independently validate scoped caller authority, checkout identity, source base, affected path ownership and review freshness when applying changes. Approval SHALL be single-use. Missing or incompatible connector state SHALL fail closed, retaining recoverable drafts and previously recorded decisions.

#### Scenario: Interrupted or replayed review
- **WHEN** a connector restarts during application or receives an already consumed ticket
- **THEN** it reports the recorded result or the need for recovery without blindly repeating a filesystem write
- **AND** unrelated files and staged changes remain untouched

#### Scenario: Connector unavailable during migration
- **WHEN** the service is offline or cannot read the configured review format
- **THEN** Studio reports source access unavailable without falling back to direct file writes or linked catalog publication
- **AND** the operator can recover the previous state without deleting its volumes

### Requirement: Review typed agent settings in Studio
A local source author with a host-approved settings branch SHALL be able to edit supported agent settings and see the exact generated changes before applying them to the checkout. A settings grant SHALL NOT confer raw Rust, creation or live publish rights.

#### Scenario: Review a registered agent
- **WHEN** the developer changes the agent display name, chooses an approved profile or adjusts a supported model call limit
- **THEN** Studio displays the selected branch, paths and generated diff including Rust changes and any owned defaults
- **AND** only a separate confirmed apply writes the reviewed changes and leaves the running agent unchanged until rebuild

#### Scenario: Prevent a stale or unauthorized edit
- **WHEN** the source, branch or reviewed settings change or the host has not granted access
- **THEN** the writer refuses the write and Studio explains how to recover without switching to direct publishing
