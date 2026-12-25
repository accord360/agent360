# Event dispatch

## ADDED Requirements

### Requirement: Durable schedule occurrences
The system SHALL persist timezone, missed-tick policy and stable occurrence identity across worker restarts.

#### Scenario: Two workers claim the same due occurrence during a clock change
- **WHEN** two workers claim the same due occurrence during a clock change
- **THEN** only one dispatch is admitted for that identity
