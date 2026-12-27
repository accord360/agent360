# agent-workspaces Specification

## Purpose

Enable the application to restrict artifact handles to authorized namespaces, mount modes and resource lifetimes.

## Requirements

### Requirement: Isolated artifact access
The system SHALL restrict artifact handles to authorized namespaces, mount modes and resource lifetimes.

#### Scenario: A write resolves outside its mount through a symbolic link
- **WHEN** a write resolves outside its mount through a symbolic link
- **THEN** the operation fails before modifying any file

### Requirement: Compose a named workspace with scoped tools
A selected workspace SHALL own its filesystem, explicit mount paths, allowed tools, resource limits, lifetime and isolation scope. Agents and workflow steps SHALL reference it by name and may narrow its operations. Project selection alone SHALL confer no permissions or perform I/O.

#### Scenario: Share one definition
- **WHEN** an analyst uses a workspace with list and read, and an editing step requests an approved write against the same definition
- **THEN** both resolve the pinned definition, only the authorized step can propose that write, and neither implicitly obtains command execution
- **AND** a missing or wrong-kind reference, duplicate tool name or unselected dependency is rejected before opening storage

#### Scenario: Use a filesystem on its own
- **WHEN** a project selects a single mounted filesystem and scoped tools without a Sandbox
- **THEN** permitted file operations work independently, and execution and its dependent tools remain unavailable

### Requirement: Route file operations by virtual mount
Workspace file operations SHALL use canonical absolute virtual paths and resolve to exactly one configured backend. They SHALL enforce mount capabilities, grant scope and quotas independent of the backend.

#### Scenario: Three independent mounts
- **WHEN** a caller lists the virtual root of a workspace with read-only local files under /repo, writable ephemeral storage at /tmp and an authorized custom backend under /reports
- **THEN** the listing exposes only accessible roots and requests reach only the bound adapter using relative paths
- **AND** writing /repo/a, renaming across mounts, accessing /repository or reading an unavailable backend fails without another backend receiving the request

#### Scenario: Deny ambiguous and escaping paths
- **WHEN** configuration has duplicate, overlapping or aliasing roots, or operations include traversal, encoded separators, drive or network prefixes, symlinks, swapped parents or special files
- **THEN** the system rejects the configuration or operation before reads, writes or enumeration outside the authorized root
- **AND** unsupported containment on a backend makes the affected mount unavailable

#### Scenario: Review and replay a mutation
- **WHEN** a tool proposes a write, deletion or replacement
- **THEN** approval binds the caller, run, mount, path, base revision, operation and proposed bytes
- **AND** drift, a stale grant or exceeded quota prevents mutation, while retry of a completed approved operation returns the same scoped receipt without repeating it

### Requirement: Keep workspace leases isolated
Each open instance SHALL bind the project, reviewed revision, initiating subject, consumer and permitted run or thread lifetime. A parent grant SHALL NOT automatically propagate into children. Reopening SHALL recheck current authorization and the pinned backend identity.

#### Scenario: Concurrent users and restart
- **WHEN** separate users use identical relative paths and one run pauses or restarts
- **THEN** the other user cannot read or mutate its files, and resume restores only authorized durable data or reports an unavailable ephemeral view
- **AND** an expired handle or changed backend cannot be silently replaced by a fresh directory

#### Scenario: Clean up a failed open
- **WHEN** a required mount fails after another adapter has allocated resources
- **THEN** acquired leases are released once, persistent data remains intact and no dependent consumer starts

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
