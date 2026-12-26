# Spec Delta

## ADDED Requirements

### Requirement: Discover independent application definitions
The public SDK SHALL register functions, agents, workflows, skills, Connected Apps, MCP servers and server-qualified tools independently, including custom apps and owned or external servers without core edits. Discovery SHALL expose versioned references, callable-backed tool presets, descriptions, I/O, effects and dependencies without execution, network calls or grants.

#### Scenario: Add an unbundled integration
- **WHEN** an application using only public SDK contracts defines a company knowledge app and its own search MCP server with a typed search tool and downstream app requirement
- **THEN** both appear alongside explicitly selected SDK definitions through the same discovery and configuration contracts without changes to core or Studio
- **AND** registering an owned or external server never hosts, deploys, connects or grants it access

#### Scenario: Reject an invalid extension
- **WHEN** a custom or built-in entry duplicates an ID in its namespace, references an absent adapter or requests unsupported capabilities or scopes
- **THEN** the project fails validation with a scoped repair location and the last valid registry remains active

#### Scenario: Discover before use
- **WHEN** a developer registers a function and an unused workflow
- **THEN** authorized SDK, CLI and Studio discovery return one definition of each with zero usages and matching versions
- **AND** an unassigned agent cannot call either one

#### Scenario: Disambiguate remote tools
- **WHEN** two approved servers each export a search operation
- **THEN** lookup by server and operation selects one and unqualified ambiguous lookup fails without contacting either

#### Scenario: Distinguish service types
- **WHEN** a project registers a Calendar app, an MCP server with a similar name and a custom app
- **THEN** all three are independently addressable without adding a hard-coded provider category or disclosing any saved account

#### Scenario: Invalid project
- **WHEN** a duplicate canonical key, invalid revision or dangling definition reference is introduced
- **THEN** validation identifies the conflicting visible declaration and preserves the prior working registry atomically

### Requirement: Separate definition, usage and execution records
The system SHALL separate immutable definitions, identified tool or step uses and pinned execution occurrences. Authorized users SHALL navigate these relationships both ways. Definitions SHALL store no saved account selection. Usage and execution views SHALL distinguish subject, per-operation connection source and permitted authentication metadata without disclosing secrets.

#### Scenario: Inspect one shared lookup
- **WHEN** a user request reads personal Calendar entries and uses an explicitly approved service connection to search company knowledge
- **THEN** the two invocations show the same user subject and different credential sources to an authorized reviewer
- **AND** copying the underlying definition confers no saved connection or authority

#### Scenario: Multiple roles
- **WHEN** a single function is used twice as a step and once as a tool
- **THEN** one definition links to three distinct placements with local labels and roles
- **AND** editing one use leaves the other two and the implementation unchanged

#### Scenario: Repeat one placement
- **WHEN** two runs execute the same placement and one operation retries
- **THEN** each logical invocation has its own identity, retries link to the original invocation and every record resolves its original binding and definition revision after rollout

### Requirement: Respect discovery boundaries
The system SHALL limit definitions, reverse usage, counts, source metadata and diagnostics to the viewer’s project, environment and permissions. Discovering an entry SHALL NOT grant execution, editing, authorization or source access.

#### Scenario: Hidden consumer
- **WHEN** a visible function has one visible consumer and one hidden consumer
- **THEN** only the visible edge is counted or returned and a denied lookup is indistinguishable from an unknown one

#### Scenario: Compatible registration
- **WHEN** a project uses legacy typed tools, steps and named executors
- **THEN** their public keys and discovery order remain stable and registrations without a shared identity are never merged on name similarity

### Requirement: Distinguish reusable triggers from route instances
The public project and application SHALL expose exactly four primary named collections for agents, workflows, tools and MCP servers. Other reusable definitions SHALL be available in owner context including channel event presets. No separate registry object SHALL be required. Project metadata, individual placements, trigger bindings, installations, filters, schedules, destinations, account selections, grants and run records SHALL stay outside its definition list.

#### Scenario: Reuse a message preset
- **WHEN** a developer selects Slack Message once and binds it to two agent workflows
- **THEN** channel wiring shows one preset with two authorized usage links, while the route settings remain separate
- **AND** selecting the preset alone neither activates ingress nor authorizes a call

#### Scenario: Resolve a project reference
- **WHEN** a developer looks up an agent, workflow, tool or MCP server by stable name through its project
- **THEN** the typed result identifies the selected definition and preserves its revision and contracts without requiring a registry object
- **AND** foreign, wrong-kind or unavailable references fail without disclosing unauthorized entries

### Requirement: Look up live components by name
The built project and application SHALL return usable handles to their own registered agents, workflows, tools and MCP servers, with reusable step logic available by name in context. Lookups SHALL preserve the actual implementation, scoped revision and callable contract. Metadata discovery SHALL be independent. No lookup SHALL initiate a call, grant permission or open a connection.

#### Scenario: Execute a selected implementation
- **WHEN** the developer selects an implementation in project.rs, obtains it by type and name and binds it at two authorized placements
- **THEN** both placements use that implementation with separate usage identities and the same reviewed revision
- **AND** a wrong kind, missing name, different project or release cannot substitute another implementation

#### Scenario: Reuse an MCP operation
- **WHEN** two selected servers expose the same operation
- **THEN** the handle resolves the operation on the chosen server only and requires authorization for that server and its downstream applications before execution
