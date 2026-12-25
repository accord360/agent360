# journal-subscriptions Specification

## Purpose

Enable the application to persist acknowledged offsets per authorized subscriber and catch up from journal sequence after lost notifications.

## Requirements

### Requirement: Recoverable subscriptions
The system SHALL persist acknowledged offsets per authorized subscriber and catch up from journal sequence after lost notifications.

#### Scenario: A notification is lost before subscriber restart
- **WHEN** a notification is lost before subscriber restart
- **THEN** the missing event is read from history and acknowledged without triggering the run again
