# Spec Delta

## ADDED Requirements

### Requirement: Replyable notification conversations
Confirmed proactive notifications SHALL be recorded once as agent-authored canonical conversation messages with delivery/run provenance. Their surface thread links MUST persist so a verified recipient reply in that thread continues the same agent conversation with notification context. Other recipients MUST NOT access its history.

#### Scenario: Reply after new notification and restart
- **WHEN** the recipient replies in a successfully delivered new notification thread after application restart
- **THEN** dispatch selects the same canonical conversation and the agent receives the notification as prior context

#### Scenario: Existing conversation notification
- **WHEN** a notification is delivered to an existing conversation
- **THEN** its history retains earlier messages, adds the notification once and remains usable for subsequent replies

#### Scenario: Another member selects the notification conversation
- **WHEN** a different caller attempts to select the recipient's notification conversation
- **THEN** access is denied without disclosing history
