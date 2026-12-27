# Spec Delta

## ADDED Requirements

### Requirement: Workflow observation and result equivalence (G3)
Direct and streaming callers SHALL receive equivalent authorized workflow outcomes including status, nested step path, visible state, pending requests and terminal output or error. Workflow streams SHALL distinguish transient progress from committed events.

#### Scenario: Disconnect during a nested wait
- **WHEN** a reader reconnects after a nested step suspended and resumed
- **THEN** it can recover committed transitions after its cursor and the same final result as inspection without starting another execution

#### Scenario: History expired
- **WHEN** a permitted reader presents an expired workflow cursor
- **THEN** the reader receives a gap and a scoped snapshot reference without reconstructed transient events

#### Scenario: Access narrows
- **WHEN** a principal loses permission to view a step before a custom progress event is delivered
- **THEN** neither that event nor its protected result fields are disclosed

#### Scenario: Recover a suspended snapshot
- **WHEN** an authorized workflow reader recovers a snapshot with pending questions
- **THEN** the corresponding state, visible prompt metadata, status and occurrence revision agree with committed events
