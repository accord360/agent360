# workflow-graphs Specification

## Purpose

Define the scoped workflow graphs behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Typed step execution
Graphs SHALL validate input and output contracts for Rust, Python, model, agent, tool and nested-workflow tasks. Agent tasks execute directly without re-entering message ingress.

#### Scenario: Replace compatible step
- **WHEN** a compatible typed step implementation is substituted
- **THEN** downstream contract checks still succeed and malformed external JSON is rejected

### Requirement: Explicit graph control
Graphs SHALL support explicit conditional routes, parallel branches, joins keyed by branch names and bounded loops.

#### Scenario: Named join
- **WHEN** parallel branches finish in a different order
- **THEN** the join receives the same named outputs

### Requirement: Packaged Python
Python tasks SHALL invoke configured packaged functions in a separate process with pinned environment metadata, JSON validation and timeouts.

#### Scenario: Timed-out function
- **WHEN** a configured Python function exceeds its timeout
- **THEN** execution returns an error and terminates the child; separate process execution is not described as a sandbox

### Requirement: Bounded keyed workflow fan-out
A workflow SHALL fan out keyed inputs to a registered child workflow, subject to configured batch and concurrency limits. All keys MUST be unique and nonempty, and every child input MUST validate before any child admission. Empty batches SHALL complete with an empty report.

#### Scenario: Valid recipient batch
- **WHEN** a workflow submits three distinct recipient inputs within its configured limits
- **THEN** each item receives its own child run and active children never exceed the concurrency limit

#### Scenario: Invalid batch
- **WHEN** a batch exceeds its maximum, repeats a key or contains an invalid child input
- **THEN** the entire batch is rejected before any child is admitted or delivery occurs

#### Scenario: Empty audience
- **WHEN** a workflow submits an empty batch
- **THEN** fan-out completes successfully with no children and an empty outcome report

### Requirement: Parent waits for child outcomes
A fan-out parent SHALL release its worker while waiting and expose the child-wait reason separately from approval. It MUST wait for every admitted child to become terminal, retain an ordered per-item report and succeed only if every child succeeds. An individual failure MUST NOT prevent other admitted children from running.

#### Scenario: Partial child failure
- **WHEN** one child fails and two children succeed
- **THEN** all three outcomes remain inspectable and the parent join fails with a structured report

#### Scenario: Waiting without approval
- **WHEN** children remain active and no approval is pending
- **THEN** inspection identifies a child wait rather than an approval request and the parent holds no execution worker

### Requirement: Fan-out inherits root run control
Children SHALL inherit the root cancellation context and original absolute deadline. A stopped root MUST prevent further child admission or execution at cooperative boundaries, and completed effects MUST remain recorded.

#### Scenario: Cancel a partially delivered batch
- **WHEN** an authorized caller cancels the root after one child delivered
- **THEN** remaining children stop at cooperative boundaries, the existing receipt remains visible and the cancelled root cannot resume

#### Scenario: Deadline expires during fan-out
- **WHEN** the root deadline expires while children are queued or executing
- **THEN** children observe that same deadline and no retry extends it

### Requirement: Cron-driven fixture workflow
The harness SHALL demonstrate a simulated UTC daily cron occurrence starting a parent summary workflow followed by per-recipient delivery children. It MUST reuse existing cron occurrence deduplication and remain opt-in without enabling a live deployment schedule.

#### Scenario: Repeated tick
- **WHEN** the fixture clock ticks the same due occurrence more than once
- **THEN** only one parent run exists for that occurrence and it prepares one basic summary for the child batch

#### Scenario: Credential-free test command
- **WHEN** the fixture digest command runs without Python setup or provider credentials
- **THEN** it executes the cron-to-parent-to-children path using the local delivery sink

### Requirement: Pinned workflow plans
The system SHALL bind input schemas, branches, joins and nested steps to the admitted plan revision.

#### Scenario: An incompatible plan replaces one awaiting a join
- **WHEN** an incompatible plan replaces one awaiting a join
- **THEN** the original plan continues or reports incompatibility without replaying completed branches
