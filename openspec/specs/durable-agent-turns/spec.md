# durable-agent-turns Specification

## Purpose

Allow an authorized host to recover an interrupted agent turn without losing committed results or blindly repeating effects.

## Requirements

### Requirement: Explicit durable admission
The host SHALL admit a durable turn only when its execution backend can persist the selected release, owner, limits, effect identities and continuation format. Unsupported requests SHALL fail before model or tool work.

#### Scenario: Volatile backend
- **WHEN** a user requests restart recovery on a volatile host
- **THEN** the host reports unsupported durability and makes zero provider calls

### Requirement: Recover committed work
The host SHALL recover the first unfinished operation under the original release and the intersection of original and current permissions, respecting cancellation and remaining budgets.

#### Scenario: Crash after tool commit
- **WHEN** the worker dies after the tool result commits and before the next model request
- **THEN** recovery uses the committed result and the tool invocation count remains one

#### Scenario: Unknown external outcome
- **WHEN** an effect may have been accepted but its receipt was never committed and no safe deduplication contract exists
- **THEN** the run requires reconciliation and no automatic second attempt occurs

#### Scenario: Competing owners
- **WHEN** a replacement worker claims a turn after its old lease expires
- **THEN** commits from the prior owner fail and only the current owner can advance the turn

#### Scenario: Approval after cancellation
- **WHEN** an approval arrives after the root run was cancelled
- **THEN** the cancelled run remains terminal and the approved action is not invoked
