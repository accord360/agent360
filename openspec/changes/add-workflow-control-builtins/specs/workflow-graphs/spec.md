# Spec Delta

## ADDED Requirements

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
