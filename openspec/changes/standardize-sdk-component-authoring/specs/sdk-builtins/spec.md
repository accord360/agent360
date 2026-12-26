# Spec Delta

## ADDED Requirements

### Requirement: Derive only authorized long-term memory tools
An agent bound to explicitly selected AgentMemory SHALL receive Recall for enabled long-term reads and Store for enabled long-term writes independently, subject to current grants. These tools SHALL require no manual tool selection. Inspection SHALL show derived origin and scope. Overlapping manual names SHALL fail validation.

#### Scenario: Restrict effective memory tools
- **WHEN** history-only, read-only, write-only and read-write agents inspect the same project
- **THEN** authorized agents respectively receive neither tool, Recall, Store or both, and an unbound agent or unauthorized user gains nothing
- **AND** callers cannot read or write another agent's or user's facts, expired or deleted records, or data after revocation

#### Scenario: Commit memory once
- **WHEN** a Store request is malformed, denied or attached to a failed or cancelled response
- **THEN** it persists no fact
- **AND** a valid authorized request commits only after success, rechecks scope and retention and cannot duplicate or restore a deleted fact on retry

### Requirement: Select typed workflow controls explicitly
The SDK SHALL provide Conditional, Parallel, Collect, For Each and Iterate as individually selectable typed steps. Workflows SHALL own topology, placements, error policy and bounds. Validation SHALL reject missing selections, incompatible edges or joins, duplicate branches and invalid limits before any effect.

#### Scenario: Choose one path and join parallel work
- **WHEN** Lead Intake branches on qualification and Demo Follow Up completes Discovery before Agenda
- **THEN** Conditional enters only the chosen path, Parallel schedules independent work and Collect receives each typed result once in declaration order
- **AND** a failed required branch cannot produce a successful partial join

#### Scenario: Traverse or repeat safely
- **WHEN** For Each receives an empty list, a bounded lead audit or an excessive request
- **THEN** empty input performs no calls, accepted items respect concurrency and produce ordered results or indexed failures, and excessive input is rejected before dispatch
- **AND** Iterate returns an initially complete seed unchanged, stops on the predicate and fails if another iteration would exceed its declared bound

#### Scenario: Recover a control step
- **WHEN** cancellation or interruption occurs after a branch, list item or loop iteration has a durable result
- **THEN** no fresh work starts while cancelled and authorized recovery retains decisions, position, budgets and completed receipts without replaying their effects

### Requirement: Call a selected agent without implicit delivery
The SDK SHALL provide an individually selectable Call Agent step. Each use SHALL bind a named agent, typed request and result, allowed actions, model limits and explicit effect and approval policy. Generation SHALL have no implicit reply or notification.

#### Scenario: Use one step with distinct targets
- **WHEN** GTM and HR select the same SDK operation with different named agents
- **THEN** each resolves the intended agent and its approved profile within the pinned project, preserves independent permissions, validates the result and exposes one shared definition with distinct usage paths
- **AND** an unselected, foreign, wrong-kind or incompatible target or a request exceeding caller grants fails before any model or tool call

#### Scenario: Review before invoking a model
- **WHEN** a GTM generation request requires approval
- **THEN** the model and its tools receive no calls before approval, denial or cancellation terminates safely and resume rechecks authority
- **AND** completed generation alone never sends a message, including on the non-chat webhook path

### Requirement: Treat generation as a recoverable effect
A model-capable call SHALL reject a pure effect declaration. The host SHALL distinguish pre-dispatch failure, known completion and uncertain external outcomes, retaining operation identity, budget, child lineage, validated results and receipts across recovery.

#### Scenario: Recover after completion
- **WHEN** a worker restarts after a recorded generation result but before an authorized subsequent Reply
- **THEN** recovery reuses the same result and tool receipts for the same placement and sends at most one permitted reply, without a second generation or approval

#### Scenario: Resolve uncertainty safely
- **WHEN** a provider may have accepted a request but there is no verifiable result
- **THEN** the run requires reconciliation unless a verified adapter contract safely resolves that same operation, and unsupported retries cannot issue a new call, tool effect or delivery
- **AND** a demonstrably pre-dispatch failure may retry under the original pin, current authorization and remaining limits
