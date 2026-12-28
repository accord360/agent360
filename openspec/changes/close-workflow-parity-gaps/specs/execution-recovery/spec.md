# Spec Delta

## ADDED Requirements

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
