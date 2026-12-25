# studio-project-sources Specification

## Purpose

Let Studio users bind an SDK project to a trusted local checkout or an authorized hosted repository using interchangeable Git providers.

## Requirements

### Requirement: One project connection flow
Studio SHALL offer a common project picker for local folders and hosted repositories independently of the selected runtime. The CLI and Studio SHALL resolve the same authorized project identity and project-relative path at the same pinned revision. Connecting SHALL have no source, build or deployment effects.

#### Scenario: Open a Git checkout with no remote
- **WHEN** a local developer chooses an authorized folder in a standalone Git repository without a remote
- **THEN** Studio identifies the checkout, current branch or detached state, commit and SDK project without requesting a hosted account
- **AND** the developer can browse that project's permitted components without implicitly enabling writes

#### Scenario: Folder has no Git identity
- **WHEN** a selected folder lacks a Git repository or has no verifiable commit
- **THEN** Studio identifies the missing prerequisite without initializing Git, inventing a revision or enabling a linked write
- **AND** existing unlinked harness access is unaffected

#### Scenario: Connect a hosted monorepo directly
- **WHEN** a developer on local, self-hosted or managed Studio selects an authorized provider, repository and branch containing GTM Agents and Coding Agents
- **THEN** Studio offers only permitted projects and selecting Coding Agents resolves its exact commit and project root without requiring a local checkout
- **AND** the CLI resolves the same source identity and neither interface opens GTM stores or runs repository code

#### Scenario: Local access is unavailable
- **WHEN** Studio has no authorized local resolver or the user requests an unapproved path
- **THEN** local browsing is unavailable with a safe explanation and the server never treats a browser path as authority to read files

### Requirement: Extensible repository providers
Agent360 SHALL publish a versioned repository-provider interface and conformance suite. GitHub, Atlassian Bitbucket and Azure Repos SHALL each implement this interface. A trusted host SHALL be able to register a customer implementation without changing SDK internals, Studio, the CLI or the shared project planner. Each provider SHALL advertise its supported operations and version.

#### Scenario: Register an independent provider
- **WHEN** a customer builds an adapter using only public contracts, registers it with an authorized host and enables it for one installation
- **THEN** the unchanged Studio and CLI discover its display name and capabilities, list authorized repositories and refs, resolve an immutable commit and open the selected project
- **AND** an unauthorized installation cannot discover the provider or its repositories

#### Scenario: Validate built-in providers
- **WHEN** the same read and identity suite exercises GitHub, Bitbucket and Azure Repos independently
- **THEN** each adapter resolves stable repository identity, paginated listings, refs and pinned project files for its own tested provider version
- **AND** the result records which tests used fixtures and which used a live installation

#### Scenario: Restrict a read-only provider
- **WHEN** a registered adapter supports reading but lacks review or write capabilities
- **THEN** authorized source browsing works, unsupported actions are disabled with a reason and direct mutation requests fail without fallback to another provider or database publication

#### Scenario: Reject ambiguous registration
- **WHEN** two adapters claim one provider key, the contract version is unsupported or a repository cannot supply stable immutable revision evidence
- **THEN** Studio cannot create a verified binding through that registration and other verified sources stay usable

### Requirement: Verified binding lifecycle
The service SHALL bind tenant, provider instance, installation, repository or checkout identity, ref, exact commit, project path and application identity. Every access SHALL recheck authorization and validate the binding against the selected project. Credentials, host filesystem paths and private provider responses SHALL stay outside browser storage, diagnostics and project files.

#### Scenario: Refresh after a branch moves
- **WHEN** the bound branch advances, the project mapping changes or the user switches projects with a draft outstanding
- **THEN** the previous confirmation expires, the original draft remains scoped to its base and Studio requires a new comparison before writing
- **AND** the deployment revision stays distinct from the refreshed source revision

#### Scenario: Mismatched runtime
- **WHEN** an attached harness belongs to another tenant, repository or project
- **THEN** Studio blocks combined edits and deployment controls without treating matching project names as proof of identity

#### Scenario: Disconnect or lose access
- **WHEN** a connection is disconnected, revoked or becomes unverifiable during a read
- **THEN** outstanding replies cannot populate another session, privileged operations fail closed and reconnect requires fresh authorization
- **AND** the source outage never changes a deployed release or destroys pending drafts

### Requirement: Safe project entry point discovery
The CLI and Studio SHALL identify the selected project declaration and distinguish unverified source, a verified build inventory and the active deployment. An index file or matching folder name SHALL grant no runtime or write authority.

#### Scenario: Connect before the first build
- **WHEN** an authorized local or hosted repository contains GTM source files and a project declaration without matching verified build metadata
- **THEN** both clients can show permitted source files and an explicit unverified state without executing repository code or claiming a running component
- **AND** an index claiming an additional agent cannot grant execution or source writes

#### Scenario: Compare two different revisions
- **WHEN** a project declaration moves or its ownership index belongs to another commit, root or application
- **THEN** Studio separates the selected source from the deployed inventory and blocks operations relying on the stale mapping until verified evidence is available

#### Scenario: Browse report resources through a read-only provider
- **WHEN** an authorized user connects to the reporting example over any supported repository provider
- **THEN** the source view can identify the declared tables, workspace and sandbox with their verification state
- **AND** discovery neither opens a store nor runs a migration, mounts a workspace, launches a job or reads rows
