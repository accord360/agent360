# Spec Delta

## ADDED Requirements

### Requirement: Teach one typed declaration per component
The public SDK SHALL provide one documented primary declaration per family with a stable name, kind, typed inputs and results or typed settings, independently testable behavior and explicit selection. Builders SHALL retain equivalent validation, execution policy and source metadata.

#### Scenario: Start outside the SDK workspace
- **WHEN** a developer follows only the published guide to create a tool, reusable step and agent with a fixture model
- **THEN** the examples compile, run offline, exercise adjacent unit tests and demonstrate selection and actual authorized invocation using public imports alone
- **AND** the author writes no graph nodes, untyped argument adapters, registration glue or credential handling

#### Scenario: Choose a named MCP Server
- **WHEN** an author selects `authoring::McpServer` with `mcp_server`
- **THEN** the reusable server and its qualified operations remain distinct from the runtime transport trait, with no implicit connection or downstream grant

#### Scenario: Compare forms and reject accidental authority
- **WHEN** the same component is authored with an attribute and with the explicit builder
- **THEN** its public contract, defaults, origin, dependencies, validation errors and authorized behavior agree
- **AND** importing either form, declaring an optional handler or referencing an unselected name grants nothing and installs no listener or dependency

#### Scenario: Upgrade an existing application
- **WHEN** a downstream crate using supported public paths, macros and registration signatures builds on the transition release before the explicit Sandbox rename
- **THEN** it still builds and executes without changing persisted IDs, and the guide maps each old name to its replacement and distinguishes genuine type changes from aliases

### Requirement: Select all workflows the same way
Projects SHALL use one public workflow selection form for self-contained workflows and those needing selected steps, agents or resources. The SDK SHALL resolve typed references within the selected project at build time, record dependencies and validate the complete enabled set before activation.

#### Scenario: Register ordinary and dependent workflows
- **WHEN** Lead Intake, GTM, HR and the enabled qualification report are selected with the same workflow spelling in either declaration order
- **THEN** both chats resolve their selected Reply and Call Agent, the report resolves its typed tables, workspace and sandbox, and each definition has one stable owner with the expected usage edges

#### Scenario: Reject invalid references before opening services
- **WHEN** a required entry is absent, the wrong kind or row type, foreign to the project, duplicated, incompatible or part of an invalid dependency cycle
- **THEN** validation identifies the authorized owner and failing use with an actionable reason and performs no provisioning, provider call or delivery

#### Scenario: Keep disabled resources dormant
- **WHEN** reporting is disabled and no report runtime is supplied
- **THEN** the ordinary project still builds, no report factory requests handles or appears executable and its inactive source remains inspectable under existing permissions

### Requirement: Keep step behavior independent of control flow
A reusable step SHALL define typed behavior once. Its workflow SHALL own transitions, inputs, effects, approvals, limits and placement names. Explicit eligibility for isolated testing SHALL remain independent of permission to execute live.

#### Scenario: Reuse internal drafting
- **WHEN** the same internal draft function runs directly, in its authorized isolated test and in Lead Intake and Demo Follow Up
- **THEN** it preserves the exact text after the existing prefix, accepts nonblank text up to 8192 UTF-8 bytes inclusive and rejects blank or oversized input, including multibyte overflow
- **AND** the function defines no terminal transition and an unapproved isolated or live request is denied

#### Scenario: Catch a contract mismatch
- **WHEN** a typed transition, branch join or iteration result cannot feed its next placement
- **THEN** the mismatch is rejected at compile time where statically known and otherwise during assembly before any effect, with the offending edge identified

### Requirement: Bind named tools and steps in either role
A selected typed tool SHALL be usable as a workflow step and selected reusable step logic SHALL be exposable as an agent tool without an intermediary function or graph. Each definition SHALL have one public name. Uses SHALL pin the target and separately constrain inputs, effects, approval and access.

#### Scenario: Import one Tool for both consumers
- **WHEN** an author imports `agent360_sdk::authoring::Tool` and defines a typed tool with `#[tool]`
- **THEN** `tool(...)` selects one Tool usable from either agent or workflow and the runtime trait remains available separately through its fully qualified path

#### Scenario: Reuse across roles
- **WHEN** a workflow selects the qualification tool as a step and a fixture agent selects reusable step logic as a tool
- **THEN** both call their original implementations by kind and name, appear in authorized where-used results and preserve mapping, caller, release, budget and operation receipts
- **AND** no graph control, isolated-test flag, account, network permission or approval authority is inherited from the opposite role

#### Scenario: Reject recursive or unsafe composition
- **WHEN** a binding targets itself through an alias, weakens an effect or approval, uses the wrong kind or escapes the permitted scope
- **THEN** validation blocks the binding or the runtime stops a dynamic cycle before the repeated effect and no alternative target is attempted

## MODIFIED Requirements

### Requirement: Share one GTM qualification decision
The GTM agent and lead intake SHALL use the same explicitly selected versioned qualification tool directly through separate bindings and preserve validated evidence for follow-up.

#### Scenario: Qualify through either path
- **WHEN** a synthetic named customer requests twelve seats at 300 USD monthly through both entry points
- **THEN** each independent run produces the same positive result from one evaluation and inspection shows the same tool revision
- **AND** 299 USD yields a negative result and incomplete input never produces a fabricated decision

#### Scenario: Review without requalifying
- **WHEN** a later sales review receives a verified qualification within that intake
- **THEN** review reuses the result without a second evaluation and rejects mismatched or caller-forged evidence

#### Scenario: Keep genuine orchestration independent
- **WHEN** an agent uses a multi-step workflow as a tool and intake invokes the qualification tool directly
- **THEN** the workflow retains its own graph and approval boundaries, and the tool has no mandatory workflow, intermediary registration or recursive alias
