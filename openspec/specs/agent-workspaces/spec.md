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
