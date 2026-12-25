# Outbound delivery

## ADDED Requirements

### Requirement: Origin-bound channel adapters
The system SHALL validate ingress authenticity and bind reply receipts to connection, thread and delivery key across retries.

#### Scenario: A signed inbound event is retried after a receipt commits
- **WHEN** a signed inbound event is retried after a receipt commits
- **THEN** the original receipt is reused without sending another reply

#### Scenario: Origin-bound channel adapters succeeds
- **WHEN** a verified user requests an authorized delegated action in a thread
- **THEN** the approved result returns once to that thread with a correlated receipt
