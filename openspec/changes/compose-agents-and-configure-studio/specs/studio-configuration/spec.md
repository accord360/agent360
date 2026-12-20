## Purpose

Enable developers and business analysts to inspect and configure a running application through a separate web Studio client.

## ADDED Requirements

### Requirement: Durable component discovery
A PostgreSQL-backed server SHALL transactionally persist every registered component's identity, dependencies, schema, safe configuration and revision history before readiness. It SHALL seed developer defaults including prompt version one once per application and environment.

#### Scenario: Concurrent first starts
- **WHEN** two instances start against an empty catalog
- **THEN** each component has one initial version and each prompt matches its developer declaration

#### Scenario: Restart and redeploy
- **WHEN** code defaults change after an analyst publishes a revision
- **THEN** the server preserves that publication, records a reviewable candidate and rejects incompatible activation without discarding history

#### Scenario: Storage unavailable
- **WHEN** configured PostgreSQL storage is unavailable
- **THEN** readiness fails without silently switching to an empty catalog

### Requirement: Authenticated management API
The application server SHALL expose scoped discovery of the entire component graph, channel availability, prompts and editable fields at startup. It SHALL enforce separate read, edit, preview and publish privileges and exclude credentials and executable code from storage and responses.

#### Scenario: Discover with limited access
- **WHEN** an authorized reader requests an agent
- **THEN** the response includes permitted effective settings, bindings, dependencies, version and field constraints without secret values

#### Scenario: Attempt to bypass policy
- **WHEN** a chat user requests administration or an analyst tries to enable Slack for Web-only HR
- **THEN** the server rejects the operation without changing state

### Requirement: Versioned publication
The server SHALL allow authorized analysts to edit developer-delegated fields across component types, validate related changes as a unit, publish atomically with concurrency checks and retain an audit history. Runs SHALL use their pinned configuration subject to current authorization.

#### Scenario: Publish a prompt and a model limit
- **WHEN** a BA publishes a valid draft within the allowed ranges
- **THEN** new runs on all instances use both changes while prior runs resume with the original revision

#### Scenario: Conflicting editors
- **WHEN** another publication advances the generation before a draft is published
- **THEN** the stale write fails with HTTP 409 and no partial update

#### Scenario: Restore
- **WHEN** a publisher restores a previous configuration
- **THEN** validation and publication produce a new audited revision without erasing history

### Requirement: Independent web Studio
The React web app in apps/studio SHALL connect through the server API and provide catalog navigation, schema-based editing, isolated preview, diff, publish and restore without direct database access.

#### Scenario: Analyst edits a prompt
- **WHEN** an analyst edits GTM instructions and previews a fixture
- **THEN** Studio displays the difference from the active prompt without touching production memory, external services or live settings until publication

#### Scenario: Close Studio
- **WHEN** Studio disconnects during a workflow
- **THEN** the application continues processing independently

### Requirement: Local sync to developer source
Studio SHALL let an authorized local developer explicitly copy selected revision fields to declared source files after reviewing a diff. It SHALL preserve unrelated edits and keep source changes independent from publication and Git operations.

#### Scenario: Bring a BA prompt into Git
- **WHEN** the developer selects the published GTM prompt in an opted-in matching local workspace, reviews the diff and confirms
- **THEN** Studio updates the bound prompt file, leaves the change uncommitted and rebuilding loads the same text without creating another publication

#### Scenario: Protect local changes
- **WHEN** a target changes after preview or conflicts with the baseline
- **THEN** Studio stops before writing and shows the conflict for review

#### Scenario: Remote or invalid target
- **WHEN** the session is remote, lacks developer permission or requests a path outside approved bindings
- **THEN** sync is unavailable and no source file changes

### Requirement: Accord360 design system
Studio SHALL use React, TanStack Start, Bun, Tailwind CSS and the shared @accord360/ui theme and shadcn/ui components. Workspace writes SHALL be limited to an explicitly enabled local development server.

#### Scenario: A BA works from the browser
- **WHEN** a BA opens the hosted Studio URL and selects GTM
- **THEN** the prompt, channel state, history and permitted publication actions appear within the shared Accord360 shell and no workspace write route is deployed

#### Scenario: Resize the editor
- **WHEN** a user narrows the window or navigates by keyboard
- **THEN** editing, review and publication remain accessible with visible focus and environment labels and no overlapping controls

### Requirement: One scoped Studio across deployment modes
Studio SHALL use one web client for local, self-hosted and managed connections. It SHALL negotiate capabilities and enforce isolation across identities, organizations, projects, applications and environments in both client and server.

#### Scenario: Switch from local to managed
- **WHEN** a developer switches while local requests and streams are pending
- **THEN** new screens show only the authorized managed workspace, discard late local responses and disable source sync without uploading local drafts

#### Scenario: Operate offline
- **WHEN** a developer connects to an isolated local runtime with fixtures
- **THEN** discovery, test execution and inspection work without an Agent360 cloud account or outbound telemetry

### Requirement: Managed resource creation
When the server advertises authoring and deployment, Studio SHALL support authorized application, agent and workflow creation using registered components and shared versioned schemas.

#### Scenario: Start from an empty managed project
- **WHEN** an authorized user creates an application, configures an agent, composes a typed workflow, previews and publishes it and requests deployment
- **THEN** Studio shows the resulting deployment state and links the active revision to its runs without requiring a local checkout

#### Scenario: Protect production
- **WHEN** a user with edit rights alone directly requests deployment
- **THEN** the server denies the operation without changing the active release
