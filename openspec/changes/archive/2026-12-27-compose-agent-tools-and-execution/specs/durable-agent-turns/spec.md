# Spec Delta

## ADDED Requirements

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
