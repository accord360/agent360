# Conversation notifications

## ADDED Requirements

### Requirement: Scoped durable signals
The system SHALL bind each signal to an authorized target and deduplicate by source, target and signal identity.

#### Scenario: A sender retries after losing an acknowledgement across restart
- **WHEN** a sender retries after losing an acknowledgement across restart
- **THEN** one inbox item exists and the retry receives its original acknowledgement
