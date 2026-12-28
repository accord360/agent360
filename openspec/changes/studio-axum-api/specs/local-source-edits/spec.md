# Spec Delta

## ADDED Requirements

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
