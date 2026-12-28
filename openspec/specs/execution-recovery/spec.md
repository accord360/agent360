# execution-recovery Specification

## Purpose

Define the scoped execution recovery behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Persistent progress
Execution SHALL store ordered events, step attempts, completed outputs, routing decisions and stable component/release references for restart resume.

#### Scenario: Restart
- **WHEN** execution restarts after a completed step
- **THEN** saved output and routing decisions are reused without rerunning that step

### Requirement: Atomic approval continuation
Approval SHALL persist exact pending action and continuation together, release execution while pending and accept one authorized decision.

#### Scenario: Approve after restart
- **WHEN** an authorized reviewer approves a persisted pending action
- **THEN** continuation resumes once and duplicate decisions cannot execute the action twice

### Requirement: Ambiguous effects
Effects SHALL use explicit idempotency or reconciliation boundaries rather than claiming automatic exactly-once delivery.

#### Scenario: Crash after effect
- **WHEN** an effect completes externally before its result is committed
- **THEN** recovery reconciles or blocks for operator input instead of blindly repeating it

### Requirement: Portable stores
Memory, SQLite and PostgreSQL adapters SHALL implement versioned execution state and optional separately scoped conversation/memory capabilities without storing workflow code or credentials.

#### Scenario: SQLite reopen
- **WHEN** a process reopens its configured SQLite database
- **THEN** checkpoints, approvals and compatible records remain available

### Requirement: Inspectable attempt history
Execution storage SHALL preserve each step attempt with its step key, attempt number, concrete input, output or error, outcome and available timestamps. Retrying SHALL append history, not replace earlier failures. Authorized run inspection SHALL expose that history without exporting payloads to telemetry.

#### Scenario: Retry after reopen
- **WHEN** a step fails, the store is reopened and the step succeeds on retry
- **THEN** inspection includes both the original failed attempt and the subsequent successful attempt with their respective inputs and results

### Requirement: Durable immutable fan-out plan
Before admitting children, the system SHALL persist the batch membership, child inputs, target release and stable child identities. Recovery MUST materialize missing children from this plan without duplicating existing children. Changed inputs or membership for the same parent step MUST be rejected.

#### Scenario: Restart during child admission
- **WHEN** a process restarts after persisting a three-item plan and admitting only one child
- **THEN** recovery retains that child identity and admits exactly the two missing planned children

#### Scenario: Audience changes after planning
- **WHEN** recipient discovery changes after a batch plan was persisted
- **THEN** the existing batch retains its original membership and new recipients affect only a future occurrence

#### Scenario: Conflicting replay
- **WHEN** a resumed parent presents changed content or a different target for the same planned step
- **THEN** recovery reports a conflict rather than creating a replacement batch

### Requirement: Independent failed-child retry
An authorized caller SHALL be able to explicitly retry an eligible failed child and resume its parent join. Completed parent steps, successful siblings, receipts and attempt histories MUST be retained. Recovery MUST NOT replay failed children without an accepted explicit retry request or retry cancelled or expired roots.

#### Scenario: Retry one failed delivery
- **WHEN** one child failed safely and an authorized caller retries it before the original root deadline
- **THEN** only that child gains a new attempt, successful siblings are not resent and the parent succeeds after all children succeed

#### Scenario: Interrupted explicit retry
- **WHEN** an accepted explicit retry is interrupted after child success but before its parent join checkpoint
- **THEN** recovery finishes the join without resending the child or successful siblings

#### Scenario: Root no longer eligible
- **WHEN** a failed-child retry targets a cancelled root or an expired original deadline
- **THEN** retry is rejected without admitting new work or extending the deadline

### Requirement: Authorized parent-child inspection
The SDK, CLI and API SHALL expose bounded parent-child outcome inspection and explicit failed-child retry. Access MUST enforce application scope, persisted parent-child relationships and root owner or configured operator authorization. Recipient identity alone MUST NOT authorize access to a scheduler-owned run.

#### Scenario: Operator inspects scheduler batch
- **WHEN** a configured operator inspects a scheduler-owned parent
- **THEN** inspection returns its child identities, statuses and attempt outcomes within the listing bound

#### Scenario: Unrelated caller or child
- **WHEN** an unauthorized caller requests a batch or a retry references a child belonging to another parent
- **THEN** the request is denied without disclosing payloads or changing run state

### Requirement: Fan-out recovery compatibility
Added fan-out checkpoint data SHALL preserve deserialization of existing non-fan-out runs. In-memory and reopened SQLite execution MUST preserve identical batch membership, child identities and completed receipts. Unsupported release/checkpoint combinations MUST fail clearly rather than reset progress.

#### Scenario: Existing workflow checkpoint
- **WHEN** a checkpoint created before fan-out support is loaded
- **THEN** its existing nested-workflow and approval state remains recoverable without requiring fan-out fields

#### Scenario: Reopened fixture storage
- **WHEN** a fixture batch is reopened from SQLite after a partial delivery
- **THEN** inspection and recovery preserve its prior plan, attempts and captured receipts

### Requirement: Queryable execution identities
SQL stores SHALL expose users, triggered_workflows and workflow_runs with entity-named ID columns rather than bare id. Workflow runs MUST retain nullable parent_run_id, application scope, status and available trigger provenance. Trigger registrations MUST have a stable triggered_workflow_id within their pinned release.

#### Scenario: Persist a scheduled run tree
- **WHEN** a cron occurrence creates a parent and recipient children
- **THEN** SQL inspection finds all execution rows with workflow_run_id, matching triggered_workflow_id and child parent_run_id pointing to the root

#### Scenario: Stable registration on restart
- **WHEN** the same application trigger definition restarts within the same release
- **THEN** its triggered_workflow_id remains unchanged and a changed definition is rejected

### Requirement: Compatible atomic SQL projections
SQL migrations SHALL preserve existing state values, revisions and known user/run identities while backfilling queryable rows. Projection updates MUST commit or roll back atomically with source checkpoint writes. Historical unknown trigger provenance MUST remain nullable, and legacy user id and parent_run fields MUST remain readable.

#### Scenario: Upgrade version one storage
- **WHEN** an existing SQLite or PostgreSQL version one database opens
- **THEN** users expose user_id, existing workflow runs expose their parent links, all application SQL tables have named ID columns and checkpoint revisions are preserved

#### Scenario: Failed projection constraint
- **WHEN** a projection write violates an identity constraint
- **THEN** the corresponding source state write is rolled back too

### Requirement: Transactional state revisions
The system SHALL atomically commit journal entries, checkpoint revisions and outgoing intents on capable stores.

#### Scenario: A write fails after staging a checkpoint
- **WHEN** a write fails after staging a checkpoint
- **THEN** reopening either SQL backend exposes only the previous complete revision

### Requirement: Independent execution branches
The system SHALL create a distinct run from an authorized compatible checkpoint with parent lineage and external effects disabled by default.

#### Scenario: A fork reaches a previously approved external write
- **WHEN** a fork reaches a previously approved external write
- **THEN** the parent remains unchanged and no approval or write authority transfers

### Requirement: Addressable workflow waits (G2)
An ordinary step SHALL support repeated typed requests for input and durable wake times. Every wait SHALL bind to a run, nested occurrence, revision and original subject, release and deadline. Waiting SHALL release the worker.

#### Scenario: Parallel human replies
- **WHEN** two iterations wait at the same step and two workers submit the same valid response to one occurrence
- **THEN** only that occurrence advances once and a further question uses a fresh revision

#### Scenario: Denied continuation
- **WHEN** a reply is malformed, stale, foreign or submitted after permission loss
- **THEN** no continuation or effect is admitted and protected data stays hidden

#### Scenario: Timer survives interruption
- **WHEN** a timed wait reopens after its wake time
- **THEN** one eligible continuation starts unless cancellation or the original deadline prevents execution

#### Scenario: Inspect nested questions
- **WHEN** a reader reopens a suspended batch containing repeated question labels
- **THEN** authorized inspection returns versioned prompt data and opaque paths and a typed reply advances only its selected index

### Requirement: Bounded failure handling (G5)
Workflows SHALL support a default retry budget, explicit step overrides, non-retryable failures, typed early success and observable finish and error notifications. Notification failure SHALL preserve the primary outcome.

#### Scenario: Interrupted retry
- **WHEN** a transient step failure schedules its only permitted retry and the worker restarts
- **THEN** the original delay and attempt count persist and exhaustion reports one terminal failure

#### Scenario: Ambiguous delivery
- **WHEN** delivery may have succeeded or a step marks a failure permanent
- **THEN** automatic retries stop and uncertain delivery requires reconciliation

#### Scenario: Controlled exit
- **WHEN** an authorized rejection ends the workflow with a valid early result
- **THEN** downstream effects are skipped and finish observers receive the recorded result

#### Scenario: Override retries and isolate observers
- **WHEN** a step overrides default retries with zero and an error observer fails
- **THEN** a single attempt is retained and the original terminal error remains available

### Requirement: Selected step replay (G6)
An authorized caller SHALL be able to fork from a compatible snapshot at a specified nested step with validated input, state and prior result overrides. Only earlier stateless pure calls within the same sequence may supply hypothetical results. The source SHALL remain unchanged and the fork SHALL inherit no approval or external write authority.

#### Scenario: Investigate a failed child
- **WHEN** an operator selects a failed child occurrence and supplies corrected input
- **THEN** a distinct run records lineage, reuses compatible prerequisites and recomputes only the affected path and its dependents

#### Scenario: Invalid replay
- **WHEN** a caller targets an active execution, missing path, inaccessible snapshot or incompatible override
- **THEN** no child or effect is created

#### Scenario: Concurrent replay requests
- **WHEN** two workers request the same replay ID with validated prior context
- **THEN** only one new lineage is admitted, its stream reflects the revised result and no supplied value can replace an approval or external receipt
