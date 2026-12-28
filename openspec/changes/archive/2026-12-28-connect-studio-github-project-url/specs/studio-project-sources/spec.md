# Spec Delta

## ADDED Requirements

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
