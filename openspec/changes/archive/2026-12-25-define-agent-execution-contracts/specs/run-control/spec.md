# Run control

## ADDED Requirements

### Requirement: Revocable grants
The system SHALL bind grants to principal, action, resource and expiry and recheck each mutation and subscription emission.

#### Scenario: A viewer loses access during an open subscription
- **WHEN** a viewer loses access during an open subscription
- **THEN** the stream closes before the next payload and subsequent commands are denied
