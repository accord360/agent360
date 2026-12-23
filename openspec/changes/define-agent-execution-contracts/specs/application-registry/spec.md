# Application registry

## ADDED Requirements

### Requirement: Scoped discovery
The system SHALL expose versioned descriptors only for authorized keys.

#### Scenario: A principal lists a registry containing a hidden agent
- **WHEN** a principal lists a registry containing a hidden agent
- **THEN** only visible descriptors appear and hidden lookup matches an unknown key
