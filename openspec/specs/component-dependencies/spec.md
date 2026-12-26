# component-dependencies Specification

## Purpose

Let application owners review and constrain all skill, MCP and service requirements of a triggered workflow before any operation is authorized.

## Requirements

### Requirement: Assign skills and MCP operations deliberately
The system SHALL persist scoped app and server registrations and their many-to-many requirements in separate relational tables without conferring access. Both agents and workflows SHALL support independent, versioned assignments of skills and specific server-qualified MCP operations. A skill SHALL declare its resource and tool needs. Selection alone SHALL never authorize implied actions.

#### Scenario: Preserve a many-to-many requirement graph
- **WHEN** two servers use the same Drive revision and one also needs Calendar for a particular tool
- **THEN** distinct scoped connected_apps and mcp_servers records and mcp_server_app_requirements edges survive restart and preserve server-wide and tool-specific requirements
- **AND** another tool does not acquire Calendar, and registration alone grants no access

#### Scenario: Reject an unsafe import
- **WHEN** a release references another tenant's app, an absent server revision, an unknown tool or a duplicate edge
- **THEN** the graph update fails atomically and existing pinned registrations remain resolvable

#### Scenario: Use a skill in two places
- **WHEN** an agent and a workflow reference the same scheduling skill with different operation allowlists
- **THEN** each sees only its authorized resources and operations and missing required access blocks the affected use before execution

#### Scenario: Refuse an unexpected operation
- **WHEN** a skill requests a write beyond its read assignment, or a server changes its pinned tool schema
- **THEN** the affected call is blocked with a review reason and no credential is sent
- **AND** registering another tool with the same name never redirects the call

### Requirement: Project transitive service requirements
Every definition and use SHALL declare external service, resource, operation and scope needs. Each triggered workflow SHALL expose the complete reachable set with reasons, including nested calls, conditional paths, built-ins, skills and MCP. This set SHALL describe potential needs separately from effective access.

#### Scenario: Explain the calendar dependency
- **WHEN** a triggered workflow calls an agent with a scheduling skill using an MCP list-events operation requiring Google Calendar read access
- **THEN** the trigger lists Google Calendar and the read requirement with the entire authorized path, even when no connection exists
- **AND** a separate read path adds a second reason without requiring a second account when both use the same authorized selection

#### Scenario: Bound alternatives
- **WHEN** a configured branch conditionally sends email or uses a built-in workspace reader
- **THEN** the manifest distinguishes conditional dependencies from unconditional ones and includes both in validation
- **AND** an unrestricted dynamic target, incompatible resource constraints or missing dependency prevents activation

#### Scenario: Refresh after a change
- **WHEN** a new skill revision requests broader scopes
- **THEN** the proposed change shows the additional requirement for review and leaves existing pinned runs and grants unchanged

### Requirement: Enforce the selected path
Execution SHALL check the selected edge against pinned needs, effective identity and current grants before each resource operation. SDK, CLI and Studio SHALL agree on the authorized dependency view without exposing hidden consumers or secret material. User-mode requirements SHALL default to personal access. A reviewed shared connection SHALL cover only its named dependency and operation on that path.

#### Scenario: Avoid ambient access
- **WHEN** two reachable branches require calendar read and write respectively and the selected path needs read
- **THEN** the read operation obtains no write authority even when a saved account can perform both

#### Scenario: Inspect restricted dependencies
- **WHEN** an operator may see a missing service but lacks access to a nested definition
- **THEN** the permitted reason remains actionable without names, paths or counts of hidden components or disclosure of credentials

### Requirement: Accumulate server and app authorization separately
The system SHALL collect an MCP server's own authentication requirement, its Connected Apps and all app requirements of selected operations, including indirect uses through skills. It SHALL keep distinct paths, scopes, provenance and connection policies even for the same app. A shared selection on one requirement SHALL NOT authorize any other requirement.

#### Scenario: Authenticate a server without sharing its authority
- **WHEN** an approved shared MCP connection authenticates one lookup that also needs personal Calendar and a separately approved shared company index
- **THEN** the manifest records three distinct choices with individual scopes and reasons and a missing Calendar grant still blocks execution
- **AND** neither a different tool on the same server nor another downstream app inherits either shared choice

#### Scenario: Enforce downstream boundaries
- **WHEN** a server cannot enforce the selected user's resource restrictions or separate its own login from downstream access
- **THEN** the protected operation remains unavailable even when the server reports a successful login

#### Scenario: Inspect a multi-app server
- **WHEN** a skill uses a server requiring its own login and Drive, and the selected operation also needs Calendar read and Sheets append
- **THEN** the trigger reports four separately resolvable requirements with server and operation reasons, minimum scopes and paths
- **AND** a valid server login alone leaves all three app requirements unresolved and the operation blocked

#### Scenario: Repeat one app across branches
- **WHEN** two system placements use the same Calendar definition with different saved connections
- **THEN** the manifest preserves both decisions and can identify only the paths affected by revoking one grant
- **AND** a direct app use never acquires the MCP server's permissions
