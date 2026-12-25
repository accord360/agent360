# Agent execution

## ADDED Requirements

### Requirement: Bounded handoffs
The system SHALL intersect child authority and remaining budget with the parent and propagate cancellation through the delegation chain.

#### Scenario: The requested child would create a delegation cycle
- **WHEN** the requested child would create a delegation cycle
- **THEN** the supervisor rejects the handoff before allocating work
