# Spec Delta

## ADDED Requirements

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
