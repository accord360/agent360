# Spec Delta

## ADDED Requirements

### Requirement: Scoped workspace filesystem and sandbox APIs
The SDK SHALL expose filesystem access and optional sandbox execution through a single workspace session bound to an authorized lease and caller scope. Every operation SHALL retain the existing grant, review, quota, isolation and replay rules.

#### Scenario: Use files without a sandbox
- **WHEN** a caller opens a filesystem-only session
- **THEN** the caller can list and read permitted paths, and approved writes and deletions return receipts
- **AND** unavailable commands, unapproved changes, foreign scopes and revoked access are denied

#### Scenario: Run a configured command
- **WHEN** a host attaches a matching sandbox and authorizes a declared command for its prepared digest
- **THEN** execution returns the bounded result and reuses existing receipts on replay
- **AND** staged outputs require separate review before they change workspace files

#### Scenario: Reject mismatched access
- **WHEN** the sandbox belongs to another workspace or the requested command exceeds the grant
- **THEN** execution fails before dispatch and the SDK does not fall back to local execution

### Requirement: SDK-managed agent workspace
The SDK SHALL inject a workspace into opted-in agent handlers using project configuration, declared access and verified invocation identity. The SDK SHALL own lease creation, backend binding, command approval enforcement and receipts.

#### Scenario: Agent uses configured workspace
- **WHEN** the host invokes a configured handler
- **THEN** the agent uses filesystem() and sandbox() without constructing host infrastructure
- **AND** missing identity, unconfigured commands and rejected approvals fail closed

#### Scenario: GTM and HR check draft length
- **WHEN** a verified user asks either agent to count words in a draft
- **THEN** the agent writes only that draft to a scoped memory filesystem and executes only the configured word counter against its staged copy
- **AND** ordinary chat, review, and the isolated lead report keep their existing behavior without launching local commands

### Requirement: Workspace-owned resources and project identity
A managed workspace SHALL own its filesystem mounts, sandbox configuration and runtime. Agents SHALL select the workspace and request scoped permissions. Project settings SHALL register caller identity independently of workspace configuration.

#### Scenario: GTM and HR share a definition
- **WHEN** either agent selects the draft workspace
- **THEN** only allowed mounts and commands are accessible and each invocation remains scoped to its caller
- **AND** ordinary chat and the independent report workflow retain existing behavior

#### Scenario: Resolve project identity
- **WHEN** the GTM project starts
- **THEN** it applies its top-level local, bearer and Slack identity policy without requiring credentials during inspection

### Requirement: Declarative workspace configuration
The SDK SHALL accept a Workspace literal containing filesystem, mount, sandbox and runtime settings and SHALL resolve these through the same checked project registration as named components.

#### Scenario: Register a configured workspace
- **WHEN** a project selects a workspace with a sandbox
- **THEN** the SDK registers both reviewed resources under their source owner, validates the mounts and grants no implicit command access

### Requirement: Project identity registration
The project! macro SHALL accept a project identity containing caller policy and an optional outbound agent identity provider. Inspection SHALL require no tokens.

#### Scenario: Resolve an agent credential
- **WHEN** a host requests a token for a registered agent
- **THEN** the selected provider receives the agent ID and any delegation request
- **AND** unknown agents and unsupported delegation fail without using caller credentials as agent tokens
