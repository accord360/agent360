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
