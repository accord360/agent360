# Spec Delta

## ADDED Requirements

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
The GTM agent and lead intake SHALL use the same versioned qualification workflow through separate bindings and preserve validated evidence for follow-up.

#### Scenario: Qualify through either path
- **WHEN** a synthetic named customer requests twelve seats at 300 USD monthly through both entry points
- **THEN** each independent run produces the same positive result from one evaluation and inspection shows the same workflow revision
- **AND** 299 USD yields a negative result and incomplete input never produces a fabricated decision

#### Scenario: Review without requalifying
- **WHEN** a later sales review receives a verified qualification within that intake
- **THEN** review reuses the result without a second evaluation and rejects mismatched or caller-forged evidence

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
