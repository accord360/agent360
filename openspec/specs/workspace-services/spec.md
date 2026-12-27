# workspace-services Specification

## Purpose

Give authorized workspace consumers optional retrieval, semantic code inspection and desktop interactions without granting access to other files or sessions.

## Requirements

### Requirement: Index and query only permitted content
A workspace SHALL expose search only when enabled, with explicit roots, mode, index lifetime, quotas and permitted consumers. Results SHALL reflect readable revisions in the caller's scope. An embedding service SHALL require independent permission to receive content.

#### Scenario: Search modes and availability
- **WHEN** an editor enables keyword search for a local documentation mount
- **THEN** indexing and ranked retrieval work offline with bounded results, virtual paths and source revisions
- **AND** enabling vector or hybrid mode without a permitted compatible index and embedding binding produces an unavailable reason without uploading data or silently changing mode

#### Scenario: Restore index freshness
- **WHEN** a file changes, moves, is deleted, expires or loses read permission after indexing
- **THEN** stale results, counts, snippets and direct document handles reveal no removed content, including during rebuild
- **AND** an authorized refresh replaces changed revisions and purges removed ones without changing a sibling scope

#### Scenario: Reuse a query in another scope
- **WHEN** another project, user or isolated thread searches identical text against a shared backend
- **THEN** no hits, rankings or totals include unreadable documents and a search grant alone cannot read unapproved roots

### Requirement: Inspect a verified project with a language server
Language-server inspection SHALL require explicit enablement, a pinned executable, duplex process support, matching authorized file revisions and a checked project root. Queries and responses SHALL stay within the approved view.

#### Scenario: Inspect a symbol
- **WHEN** a permitted user requests hover, definitions, implementations or diagnostics at a valid position in the mapped project
- **THEN** the service lazily starts the approved server, returns bounded results with virtual locations and omits out-of-root locations
- **AND** a source change invalidates stale answers and an idle or cancelled session releases its process

#### Scenario: Mismatch or unsupported operation
- **WHEN** the binary, process capability or shared view is unavailable, the position is invalid, or a server requests edits or commands
- **THEN** the system denies the affected request without installing software, mutating files, invoking arbitrary code or disabling unrelated file tools

### Requirement: Gate computer sessions separately
Computer actions SHALL require an explicitly enabled desktop-capable provider, a private session and separate observation and interaction permissions. Screens and input SHALL be treated as sensitive.

#### Scenario: Unsupported desktop
- **WHEN** only a filesystem, ordinary local process or headless command adapter is available
- **THEN** no computer tool is advertised and a forged action cannot reach the operator's desktop

#### Scenario: Control one approved desktop
- **WHEN** an authorized session captures a screenshot and requests a click or keystroke
- **THEN** observation does not grant interaction, external effects require approved intent and an expired or foreign session fails closed
- **AND** closing the session releases its input handles and private frames without preserving pixels or typed text in telemetry
