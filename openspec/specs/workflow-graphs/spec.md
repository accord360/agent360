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

### Requirement: Workflow built-in registration and inspection
The SDK SHALL provide versioned Conditional, Switch, Iterator and Collect graph definitions without requiring application implementations of their control logic. Studio SHALL show each once with a Built-in badge, usage, typed configuration, validation, graph labels and authorized run state. Editing a placement SHALL preserve the read-only SDK definition and other placements.

#### Scenario: Discover and configure
- **WHEN** an author adds a built-in from Steps or the workflow editor
- **THEN** Studio presents only permitted targets, validates required fields and displays branch order, case labels, iteration body or join inputs as appropriate

#### Scenario: Inspect without disclosure
- **WHEN** an operator inspects a run with restricted step access
- **THEN** Studio shows authorized decisions, progress, waiting and failure states without exposing hidden inputs, credentials or inaccessible step outputs

### Requirement: Ordered Conditional
Conditional SHALL require one If, zero or more ordered Elif (Else If) branches and exactly one final Else. It SHALL evaluate typed boolean predicates in order, short-circuit at the first true result and follow one declared target. Evaluation errors SHALL fail the decision.

#### Scenario: Multiple predicates match
- **WHEN** If is false and two Elif predicates would match
- **THEN** only the first matching Elif runs and later predicates are not evaluated

#### Scenario: No match
- **WHEN** no predicate is true
- **THEN** only Else executes

#### Scenario: Invalid predicate
- **WHEN** an evaluated predicate errors or yields a non-boolean value
- **THEN** the workflow fails without taking Else or starting a branch

### Requirement: Switch with explicit Default
Switch SHALL evaluate a selector once for a committed decision and choose one exact typed case or an explicit Default. The SDK and Studio SHALL reject duplicate case values, missing Default, incompatible types and unknown targets before publishing.

#### Scenario: Select a case or Default
- **WHEN** a valid selector has a matching case
- **THEN** that case alone runs, while a valid unmatched value selects only Default

#### Scenario: Invalid selector
- **WHEN** selector evaluation fails or its type differs from the declared type
- **THEN** no case or Default runs and the decision fails

### Requirement: Bounded Iterator
Iterator SHALL validate a finite ordered collection and configured limits before scheduling work. Each item SHALL have an isolated execution path with its stable index and item value. Results SHALL follow input order regardless of timing. A terminal item failure SHALL block downstream success.

#### Scenario: Duplicate items finish out of order
- **WHEN** two equal items occupy different indices and the second completes first
- **THEN** both run independently and their results keep the original positions

#### Scenario: Empty collection
- **WHEN** the input is an empty collection
- **THEN** Iterator returns an empty list and schedules no body work

#### Scenario: Invalid or excessive input
- **WHEN** input is not a collection or exceeds the workflow budget
- **THEN** execution fails before any body effect starts

### Requirement: Durable control decisions
All four built-ins SHALL retain pinned workflow and configuration versions, authorization, run controls and checkpoint identities. Recovery SHALL use recorded decisions and successful outputs without repeating confirmed effects. Existing graph transitions and pending runs SHALL retain their original semantics.

#### Scenario: Resume after approval
- **WHEN** a target waits for approval and a newer workflow changes the route
- **THEN** the prior run continues on the recorded target with its pinned configuration and current authorization

#### Scenario: Cancellation or deadline
- **WHEN** cancellation or a deadline stops outstanding work
- **THEN** no new item, branch or downstream step starts and confirmed progress remains inspectable

### Requirement: Strict SDK Collect join
The SDK SHALL provide Collect as a pure built-in parallel join. It SHALL return a complete map keyed by unique branch entry step names independent of timing and SHALL only run after successful completion of all required branches. Studio SHALL identify Collect as a workflow built-in independently of messaging operations.

#### Scenario: Out-of-order success
- **WHEN** required steps complete in reverse order with different branch labels
- **THEN** Collect returns their results keyed by step name and the next step runs once

#### Scenario: Approval and replay
- **WHEN** one branch awaits approval or retry and the workflow reopens
- **THEN** the join waits, completed branches retain their recorded outputs, and replay does not repeat downstream effects

#### Scenario: Terminal failure
- **WHEN** any required branch fails after applicable retries
- **THEN** the workflow fails, Collect emits no partial result, and no downstream delivery runs

#### Scenario: Invalid placement
- **WHEN** a workflow places Collect outside a parallel join or repeats a branch entry name
- **THEN** assembly rejects the graph
