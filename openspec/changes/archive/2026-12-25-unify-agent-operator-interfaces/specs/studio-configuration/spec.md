# Studio configuration

## ADDED Requirements

### Requirement: Agent tool assignments
The system SHALL let authorized editors discover eligible tools, inspect assignments and publish per-agent changes with generation checks.

#### Scenario: One agent disables a shared tool and publishes while a second agent retains it
- **WHEN** one agent disables a shared tool and publishes while a second agent retains it
- **THEN** new runs honor each assignment independently and stale drafts conflict

#### Scenario: Agent tool assignments succeeds
- **WHEN** an authorized editor enables a registered tool in a valid draft
- **THEN** only publication makes it available to new runs and existing runs retain their pinned revision
