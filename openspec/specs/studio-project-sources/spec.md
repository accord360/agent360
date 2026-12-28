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

### Requirement: Connect project without entering credentials manually

Studio SHALL offer **Open local repository** and **Connect with GitHub** directly on **Connect project**, independently of a running application. Neither flow SHALL request a source access token, personal access token or runtime token during setup, switching, retry or reconnection. Studio SHALL keep connector and provider credentials server-side and retain the manual picker for authorized sources.

#### Scenario: Open a local repository without a remote
- **WHEN** the developer chooses **Open local repository** on an authorized local host
- **THEN** Studio offers host-approved checkouts by display name, including repositories without a remote
- **AND** the developer can select the project and inspect the current branch or detached commit without signing into GitHub or a runtime

#### Scenario: Local access is unavailable
- **WHEN** the host cannot authorize the requester, the checkout is unapproved or the connector is absent
- **THEN** Studio explains how to enable local access or retry without accepting an arbitrary server path, exposing private inventory or requesting a secret
- **AND** GitHub remains independently selectable

#### Scenario: Connect with GitHub
- **WHEN** a developer selects **Connect with GitHub** and approves access through GitHub
- **THEN** Studio returns to the picker and offers only installations and repositories authorized for both the user and the host
- **AND** the developer can use a folder link or manual selection to confirm the exact project and commit without granting write access

#### Scenario: GitHub setup is missing or authorization fails
- **WHEN** GitHub is unconfigured, approval is cancelled, a callback is invalid or replayed, or no repository is authorized
- **THEN** Studio explains the available setup or retry action without disclosing secrets or expanding access
- **AND** a failed attempt cannot replace a previously authorized selection or silently switch providers

#### Scenario: Session ends or access changes
- **WHEN** the user disconnects, changes account, loses permission or the source session expires
- **THEN** Studio invalidates affected sessions, previews, tickets and pending replies, removes obsolete source details and offers the applicable connection action again
- **AND** reconnecting requires fresh authorization without a token prompt and leaves independent runtime access unchanged

### Requirement: Select an Agent360 project by GitHub folder link

Studio SHALL offer **Agent360 project location** after GitHub authorization alongside manual selection. It SHALL resolve HTTPS GitHub.com tree links through authorized source discovery and require confirmation of an exact project root at a pinned commit before opening.

#### Scenario: Locate the GTM Agents project
- **WHEN** a user with source access enters `https://github.com/accord360/agent360/tree/main/apps/examples/gtm-agents` and the project is available
- **THEN** Studio previews the discovered application, repository `accord360/agent360`, branch `main`, commit and directory `apps/examples/gtm-agents`
- **AND** confirmation opens the same read-only inventory as manual selection without requiring a runtime login

#### Scenario: Branch includes slashes
- **WHEN** the link uniquely matches an authorized branch containing slashes and a discovered project root
- **THEN** Studio preserves the full branch and root
- **AND** if multiple interpretations or installations are possible Studio requires explicit selection before opening

#### Scenario: Invalid or inaccessible location
- **WHEN** a link contains credentials, unsafe path segments or an unsupported origin or the connector cannot authorize the repository, branch or exact project
- **THEN** Studio shows corrective guidance without fetching the pasted URL, revealing private inventory or selecting a fallback project
- **AND** manual and local selection remain available subject to their existing access rules

#### Scenario: Preview loses validity
- **WHEN** the input changes, access expires or the branch moves before confirmation
- **THEN** Studio prevents opening the stale preview and requires fresh resolution and confirmation

### Requirement: Persistent Studio source identity

Studio SHALL show the active project's authorized repository name, branch and abbreviated commit hash in the shared header on Dashboard, Runs & traces and other workspace views for local and hosted sources. The full copyable hash and project directory SHALL be accessible by keyboard and on narrow screens.

#### Scenario: Local checkout without a remote
- **WHEN** a linked local project has an authorized checkout without a remote
- **THEN** Studio shows its approved name, current branch and commit across navigation
- **AND** a detached checkout shows Detached HEAD and the commit instead of a guessed branch

#### Scenario: Hosted source differs from deployment
- **WHEN** a hosted project is pinned to a different commit from its verified deployment
- **THEN** Studio identifies the source revision and labels the deployed revision separately

#### Scenario: Connection changes or is unavailable
- **WHEN** a project switches, refreshes, disconnects or loses access
- **THEN** Studio clears stale details and shows only the current authorized revision or a clear unavailable state
- **AND** a runtime-only session offers Connect project without exposing unrelated repository details
