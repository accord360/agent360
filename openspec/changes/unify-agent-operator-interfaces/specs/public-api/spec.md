# Public api

## ADDED Requirements

### Requirement: Versioned command transport
The system SHALL negotiate API versions and expose typed errors, scoped pagination and idempotent mutation keys.

#### Scenario: A caller reuses a mutation key with different content
- **WHEN** a caller reuses a mutation key with different content
- **THEN** the API returns conflict without applying a second command

### Requirement: Remote client consistency
The system SHALL preserve run identity, cancellation, cursor gaps and authorization errors across Rust and TypeScript remote clients.

#### Scenario: A remote cursor predates retained history
- **WHEN** a remote cursor predates retained history
- **THEN** both clients surface the gap without submitting another turn

### Requirement: Machine-readable command results
The system SHALL offer stable JSON and documented exit codes for discovery, run control and inspection.

#### Scenario: A scripted inspection is denied
- **WHEN** a scripted inspection is denied
- **THEN** the process exits nonzero with the SDK error code and no protected details
