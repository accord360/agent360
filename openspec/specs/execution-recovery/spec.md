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
