# model-routing Specification

## Purpose

Enable the application to resolve aliases using required capabilities, policy and remaining budget before transport.

## Requirements

### Requirement: Eligible fallback routes
The system SHALL resolve aliases using required capabilities, policy and remaining budget before transport.

#### Scenario: A paid request times out after submission with unknown outcome
- **WHEN** a paid request times out after submission with unknown outcome
- **THEN** the route reports uncertainty and no automatic fallback incurs another charge
