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

### Requirement: Human decisions on tool calls
The SDK SHALL support unconditional and conditional tool approval and tool-initiated suspension with a typed resume schema. Pending requests SHALL expose a safe explanation and stable run and call identifiers. Decisions SHALL require fresh authority and bind to the exact pending operation.

#### Scenario: Review an effect
- **WHEN** an agent or tool requires approval for the supplied arguments
- **THEN** the effect waits for approval and a decline with optional reason resolves the call without executing it

#### Scenario: Resume after clarification
- **WHEN** a tool requests missing details and an authorized caller supplies valid data after restart on durable storage
- **THEN** the tool receives the validated answer at its continuation and prior completed work is reused

#### Scenario: Reject stale or duplicate responses
- **WHEN** a response has invalid data, changed arguments, wrong caller, cancelled run or an already consumed request
- **THEN** no effect is dispatched and invalid input leaves an otherwise valid pending request available for correction

### Requirement: Durable ownership and delegation
The runtime SHALL fence stale workers and allow scoped enumeration and resumption of independent pending calls across delegates.

#### Scenario: Durable ownership and delegation
- **WHEN** a worker loses ownership during a child approval
- **THEN** only the current authorized owner can commit a decision or continue

### Requirement: Correlated suspension and recovery
Durable agents SHALL expose authorized suspended runs and support sibling and child calls with independent decisions.

#### Scenario: Parallel approvals survive restart
- **WHEN** a supervisor resumes after one child was approved and another suspended
- **THEN** listing pending calls returns only the unresolved child, declining that child dispatches no effect, and the approved result is reused once

#### Scenario: Durable adapter replay
- **WHEN** an external scheduler redelivers a completed invocation or a stale worker submits an acknowledgment
- **THEN** ownership and release checks reject stale writes and redelivery returns committed results without rerunning handlers
