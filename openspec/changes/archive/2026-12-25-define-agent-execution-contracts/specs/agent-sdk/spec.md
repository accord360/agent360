# Agent sdk

## ADDED Requirements

### Requirement: Concurrent session submission
The system SHALL serialize authorized sends by thread with explicit queue or reject behavior and scoped request keys.

#### Scenario: An accepted message is submitted again with the same key and content
- **WHEN** an accepted message is submitted again with the same key and content
- **THEN** both callers receive the same run identity and only one message is appended
