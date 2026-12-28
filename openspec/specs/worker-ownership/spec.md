# worker-ownership Specification

## Purpose

Enable the application to issue expiring claims with increasing fences and check ownership at every durable transition.

## Requirements

### Requirement: Fenced worker claims
The system SHALL issue expiring claims with increasing fences and check ownership at every durable transition.

#### Scenario: A suspended worker returns after another worker takes over
- **WHEN** a suspended worker returns after another worker takes over
- **THEN** only the current owner can commit or issue new effects

#### Scenario: Fenced worker claims succeeds
- **WHEN** an owner disappears after a tool receipt commits and its claim expires
- **THEN** a replacement continues from the committed revision and reuses the receipt

### Requirement: Qualified workflow execution adapters (G9)
A deployment SHALL declare and pin a compatible execution adapter per run, defaulting to native execution. Alternate adapters SHALL demonstrate the required capabilities for the selected plan before admission.

#### Scenario: Redelivered execution
- **WHEN** the qualified adapter receives the same dispatch after a worker has lost ownership
- **THEN** only the current owner can advance the original run and confirmed receipts are reused

#### Scenario: Missing runner capability
- **WHEN** the selected adapter lacks a required durable wait or cannot enforce the pinned subject and deadline
- **THEN** admission fails before dispatch with a capability reason and no silent fallback

#### Scenario: Separate dispatch and completion
- **WHEN** a scheduled worker loses its claim after admission
- **THEN** history distinguishes admission from completion and stale ownership cannot publish a terminal result
