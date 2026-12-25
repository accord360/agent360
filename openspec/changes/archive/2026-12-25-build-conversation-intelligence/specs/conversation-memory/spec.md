# Conversation memory

## ADDED Requirements

### Requirement: Structured working memory
The system SHALL version scoped working facts and enforce explicit write, edit, retention and deletion policies independently of message history.

#### Scenario: A user deletes a fact referenced by a derived thread
- **WHEN** a user deletes a fact referenced by a derived thread
- **THEN** subsequent recall excludes that fact in both scopes
