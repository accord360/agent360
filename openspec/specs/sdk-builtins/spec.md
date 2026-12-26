# sdk-builtins Specification

## Purpose

Offer reusable SDK definitions for common processing, messaging and scoped resource operations with explicit selection and ordinary application policy.

## Requirements

### Requirement: Select SDK entries explicitly
The SDK SHALL provide independently selectable functions, agents, tool and step presets, workflows, Connected App definitions and MCP server definitions. Listing or importing the catalog SHALL register nothing, select no model and confer no authority.

#### Scenario: Opt into app and server definitions separately
- **WHEN** a developer selects the SDK Calendar app alone and later explicitly registers the Scheduling MCP server referencing it
- **THEN** only selected definitions appear and neither import nor registration activates a service, starts a host, contacts an endpoint, connects an account or creates a grant
- **AND** an absent or incompatible app prevents use of the server without automatically installing a dependency

#### Scenario: Treat custom and bundled entries alike
- **WHEN** an application registers built-in and unbundled app and server definitions through the public SDK
- **THEN** the same duplicate checks, capability validation, scoped discovery, grant requirements, Studio views and denial rules apply to both

#### Scenario: Install without selecting
- **WHEN** an application imports and lists the built-in catalog
- **THEN** its registry, model requests, grants and active workflows remain unchanged

#### Scenario: Select one preset
- **WHEN** an author registers a summary agent with a local name and an allowed model
- **THEN** only explicitly selected dependencies and the named agent appear
- **AND** a missing required dependency or naming collision fails before startup

### Requirement: Process information with typed presets
Authors SHALL be able to assemble summarization and extraction from unstructured input into a supplied schema using the same versioned contracts as project definitions.

#### Scenario: Extract a record
- **WHEN** a selected extraction function runs against text with an approved model and a supplied schema
- **THEN** a valid record reaches the mapped next step while a malformed result produces a schema failure with no downstream delivery

#### Scenario: Request two extraction schemas
- **WHEN** two bindings request different typed outputs from the built-in extraction agent
- **THEN** each validates against its own requested schema and a retry cannot replace the locked shape

#### Scenario: Compose a summary
- **WHEN** a summary agent is used as a tool in one agent and a step in a digest workflow
- **THEN** both uses reference the same version and keep independent descriptions, limits and receipts

### Requirement: Constrain built-in actions
The SDK SHALL offer reply to origin, notify group, memory recall, workspace list, read and write, and a composed digest workflow. Every activity SHALL honor the same policy, identity, approvals, limits, isolation and effect accounting as a custom binding. A built-in SHALL receive the same operation-specific authorization checks as custom logic.

#### Scenario: Use a preset after shared retrieval
- **WHEN** a company lookup uses an approved shared connection and invokes a preset that needs another service
- **THEN** the preset cannot reuse the lookup credential and requires its own independently authorized dependency
- **AND** a missing personal grant never causes the preset to switch to a shared connection

#### Scenario: Send a digest once
- **WHEN** a selected digest workflow summarizes records and notifies an explicitly authorized group through a test transport
- **THEN** each authorized destination receives one logical notification across retries and a reply action remains restricted to its verified origin

#### Scenario: Restrict reads and writes
- **WHEN** an agent can recall its own memory and read a specified workspace but lacks write or delivery access
- **THEN** permitted reads stay in scope and attempts to access another scope, escape the workspace, write or send are refused before the effect

#### Scenario: Inspect safely
- **WHEN** a draft uses a built-in with live effects
- **THEN** only authorized simulation runs and missing fixtures cannot activate real actions

### Requirement: Audit all GTM component selections at the project root
GTM project.rs SHALL explicitly select each SDK built-in separately from local definitions and pass registered handles into consumers. Graphs, macros and blanket packs SHALL NOT implicitly install dependencies or grant access.

#### Scenario: Follow a reply from registration to both flows
- **WHEN** a developer inspects GTM project.rs and follows the SDK Reply selection
- **THEN** the contextual workflow and step views show one SDK origin with links to the registered GTM and HR workflow placements and both can reply to their verified origin under ordinary policy

#### Scenario: Remove or omit a selection
- **WHEN** a registered workflow references an omitted SDK entry
- **THEN** project validation identifies the missing dependency before dispatch and all other unselected entries remain undiscoverable and unusable

### Requirement: Select Slack Message once
The SDK SHALL offer a reusable Slack Message trigger preset without installing a channel, granting access or starting a listener.

#### Scenario: Reuse a message preset
- **WHEN** a developer selects Slack Message once and binds it to two agent workflows
- **THEN** channel wiring shows one preset with two authorized usage links, while the route settings remain separate
- **AND** selecting the preset alone neither activates ingress nor authorizes a call
