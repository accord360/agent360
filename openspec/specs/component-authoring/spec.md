# component-authoring Specification

## Purpose

Reduce repetitive Rust registration code while preserving the typed APIs and
explicit wiring available to component and application authors.

## Requirements

### Requirement: Optional shorthand for agent and tool registrations

The SDK SHALL expose optional function attributes for agents, tools, steps and
workflows, plus compatible function-like helpers for agents/tools. Helpers SHALL
use public typed registration contracts, infer input/successful-output schemas
from supported signatures and retain explicit constructor alternatives.

#### Scenario: Compose a mixed category collection

- **WHEN** an author combines macro-generated entries with manually constructed entries
- **THEN** the category exports one typed collection and the agent execution applies the same configuration and registry validation to every entry

#### Scenario: Diagnose an invalid registration

- **WHEN** an author omits a required macro argument or supplies an incompatible provider or tool handler
- **THEN** compilation fails with a diagnostic identifying the relevant argument or type contract

### Requirement: Reuse one declaration system

Authoring helpers SHALL use the established typed configuration and
registration contracts. Workflow steps, triggers, services and collection
composition SHALL remain available through ordinary Rust types and builders.

#### Scenario: Inject settings into an authored component

- **WHEN** an agent or tool uses a settings-backed factory
- **THEN** its typed declaration is discovered and resolved through the same launcher path regardless of how its registration is written

### Requirement: Callable typed functions with explicit execution choices

Annotated handlers SHALL stay directly callable and infer schemas/contracts from
their input and successful output types. Function names/docs SHALL provide
overridable metadata. Agent resources/policy and workflow topology, effects,
approvals, versions and bounds SHALL remain explicit. A workflow function SHALL
execute its graph entry, without claiming arbitrary-body translation to topology.

#### Scenario: Register an annotated component

- **WHEN** an author explicitly registers a generated companion
- **THEN** its typed handler enters the ordinary validated registry without global discovery

#### Scenario: Reject unsupported handlers

- **WHEN** a handler is async, generic, has borrowed input, lacks Result output or has an incompatible context/provider
- **THEN** compilation rejects it with a relevant signature or type diagnostic

### Requirement: Attach typed function tools directly

Developers SHALL be able to expose named, typed Rust parameters as tool
arguments and attach the resulting tool to an agent without defining a
separate request struct or manually assembling a schema.

#### Scenario: Pricing function
- **WHEN** a developer declares a pricing tool with a named unsigned seat count and a numeric return value
- **THEN** the tool schema contains the seat parameter and the agent can execute a valid call and return the typed result

#### Scenario: Invalid arguments
- **WHEN** a model supplies an incompatible type for a required parameter
- **THEN** the handler is never invoked and the existing tool validation error path applies

#### Scenario: Legacy and fallible handlers
- **WHEN** an application mixes existing request-struct tools and named-parameter tools returning a result
- **THEN** both can be attached explicitly and a handler error remains an execution failure

### Requirement: Composable workflow definitions

Developers SHALL be able to assemble typed steps, branches, parallel paths,
joins and approvals through one workflow declaration with access to existing
advanced graph features.

#### Scenario: Review a parallel result
- **WHEN** a workflow joins named branches and requires human review
- **THEN** the reviewer can inspect the joined result and a permitted decision resumes from the saved checkpoint without rerunning completed branches

#### Scenario: Invalid topology
- **WHEN** a workflow refers to a missing step, tool, delegate or workflow
- **THEN** validation identifies the unresolved reference before execution

### Requirement: Direct typed composition
The SDK SHALL support attaching named function tools, composing typed steps sequentially and targeting an agent by handle without positional references, manual node records or duplicate registrations. Existing explicit graph APIs SHALL remain supported.

#### Scenario: Compose a reviewed call
- **WHEN** validation is followed by a reviewed answer targeting GTM
- **THEN** the emitted graph retains stable IDs, types, effects, bounds and review checks and can resume a saved approval

#### Scenario: Incorrect step types
- **WHEN** a step cannot consume the preceding output
- **THEN** composition fails at compile time or during validation before execution

### Requirement: Agent-owned surface bindings
An agent SHALL explicitly select inbound surfaces independently of shared transport installation. The host SHALL derive permitted routes and discovery metadata from these bindings.

#### Scenario: Shared installation
- **WHEN** GTM declares Web and Slack and HR declares Web
- **THEN** HR cannot receive Slack traffic through GTM's installation and both agents remain reachable on Web

#### Scenario: Invalid wiring
- **WHEN** a required connection is unresolved or destinations are ambiguous
- **THEN** startup rejects the affected configuration before accepting traffic

### Requirement: Origin-scoped replies
The GTM example SHALL route each reply only to the originating surface and conversation, preserving the thread where applicable. Cross-surface conversation sharing is deferred.

#### Scenario: One user contacts GTM on two channels
- **WHEN** a user has concurrent Web and Slack conversations with GTM
- **THEN** each turn replies only in its originating conversation and a Slack reply stays in its original thread

### Requirement: Durable For Each
The SDK and runtime SHALL support a For Each transition over a list or bounded integer range, executing a step or a workflow call for each item with ordered results, sequential or bounded parallel scheduling and explicit failure policy.

#### Scenario: Retry or resume
- **WHEN** an iteration fails or pauses
- **THEN** completed items keep stable indexed checkpoints, retry or approval resumes unfinished work, and the join waits for all required results

#### Scenario: Collect item outcomes
- **WHEN** the author chooses to collect errors
- **THEN** the join receives ordered success or error outcomes, retaining cancellation, graph budgets and effect reconciliation protections

### Requirement: Schema consistency
The system SHALL derive identical schemas for equivalent builder and macro declarations.

#### Scenario: Two components declare the same canonical key
- **WHEN** two components declare the same canonical key
- **THEN** registration fails before the host serves any component

### Requirement: Bind a callable in either role
An application SHALL be able to use each registered function, workflow and agent as an agent tool and as a workflow step. Each use SHALL own its name, description, explicit input and result mapping, target revision, limits and permission ceiling independently of its definition.

#### Scenario: Use a tool in a workflow
- **WHEN** a workflow binds a callable already offered as a tool
- **THEN** it can map its step input and output differently and restrict access without inheriting the agent's grants or changing the tool

#### Scenario: Expose step logic to an agent
- **WHEN** an author selects a step's reusable callable for a tool
- **THEN** the agent receives only the approved description and contract
- **AND** branching, waits and graph control stay private and graph-only operations cannot be exposed as callable logic

#### Scenario: Reject an invalid mapping
- **WHEN** a binding omits a required field, introduces an incompatible type or attempts to grant extra permission
- **THEN** validation identifies the binding before publication and leaves existing uses unchanged

### Requirement: Fix contracts at the point of composition
Functions and workflows SHALL retain fixed input, output and logic for a definition version. Agent calls SHALL permit text, messages or structured input and an optional requested output schema per invocation. Configured uses SHALL lock validated formats and result schemas for that revision, including across retries.

#### Scenario: Adapt one agent twice
- **WHEN** one caller requests text and another requests a typed record from the same agent
- **THEN** both uses keep independent contracts and a direct caller may choose a supported contract without mutating either use

#### Scenario: Reject a substituted contract
- **WHEN** a caller attempts to override a configured schema or the selected model cannot satisfy it
- **THEN** execution fails before invoking the provider and no untyped fallback runs

#### Scenario: Reject a bad result
- **WHEN** a child returns output that fails its definition or requested result schema
- **THEN** the caller receives a bounded contract error and no unvalidated value reaches a downstream action

### Requirement: Preserve nested execution boundaries
Nested calls SHALL retain scope, effective subject, release, caller lineage, distinct placement paths for independent connection policies, cumulative limits and narrowed grants. Repeated delivery SHALL reuse the logical call receipt. Unbounded recursion SHALL be rejected. Shared service authorization SHALL remain confined to the exact authorized placement, dependency, operation and resource scope.

#### Scenario: Call shared logic in two branches
- **WHEN** two placements call the same knowledge workflow and only the first placement's lookup has an approved shared binding
- **THEN** the second placement and all unapproved nested calls retain the personal default even when the same function, alias or resource is involved
- **AND** no mapping, copied placement or model argument can transfer or select that shared authorization

#### Scenario: Resume a nested approval
- **WHEN** a workflow calls an agent whose workflow tool pauses for approval and is retried after restart
- **THEN** the parent waits and resumes from the same authorized child exactly once without repeating a completed effect

#### Scenario: Contain runaway calls
- **WHEN** a cycle lacks a bound or nested execution exhausts depth, deadline or budget
- **THEN** the unsafe graph or next call is rejected and the caller can inspect the failing use
- **AND** cancellation propagates to outstanding children and prevents further effects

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

### Requirement: Simplify everyday SDK authoring
The SDK SHALL support concise optional declarations for project components while preserving explicit builders, stable identities, project policy and source ownership. GTM SHALL demonstrate reduced agent, workflow, step, tool and trigger boilerplate without hiding its business logic.

#### Scenario: Compare explicit and concise declarations
- **WHEN** a developer builds equivalent definitions both ways
- **THEN** graph transitions, contracts, dependencies, source mapping, model budgets and trigger authorization remain equivalent

#### Scenario: Migrate the GTM project
- **WHEN** GTM and HR use the concise project helpers and the demo follow-up graph executes
- **THEN** HR remains web-only, GTM retains Slack and verified follow-up, and both parallel branches join in the same order with the same result

#### Scenario: Choose macro or builder per declaration
- **WHEN** a developer lists selections in the project-level macro in project.rs and uses optional registration syntax for each registrable kind including all seven families, tool and step presets, bindings, triggers and supporting resources
- **THEN** each explicit declaration passes through the same typed builder, validation, grants, discovery and source mapping as the non-macro form
- **AND** declaring or importing helpers alone installs nothing and carries no credential material

### Requirement: Author trigger presets independently
Macro and builder registration SHALL distinguish reusable trigger definitions from concrete route configuration without changing legacy identities.

#### Scenario: Reuse a message preset
- **WHEN** a developer selects Slack Message once and binds it to two agent workflows
- **THEN** channel wiring shows one preset with two authorized usage links, while the route settings remain separate
- **AND** selecting the preset alone neither activates ingress nor authorizes a call

### Requirement: Compose selected named bodies
The SDK SHALL bind named tools and reusable step bodies in either role alongside named agents and workflows without copying graph control or implicitly selecting dependencies.

#### Scenario: One selection in two contexts
- **WHEN** project.rs selects a named step implementation and a named tool once each
- **THEN** each implementation can be called through a workflow step and an agent tool with its own placement permissions
- **AND** no extra top-level collection or registration is necessary

### Requirement: Resolve components from a running call
The host SHALL pass read-only scoped project access from the initiating call through every nested call. Resolution SHALL use the same pinned implementations, approved placements, subject, narrowed limits, operation policy and trace ancestry. Retry and resume SHALL reconstruct access from durable pins without a process-global project, mutable application or user-provided credential fields.

#### Scenario: Resolve inside a nested call
- **WHEN** a user agent invokes a workflow whose step calls a tool after resume
- **THEN** the step can resolve and execute the original authorized tool via its context and the child trace carries the parent path and original subject
- **AND** access to a sibling binding, unapproved tool or newer project revision is denied before invocation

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
