# Execution recovery

## ADDED Requirements

### Requirement: Transactional state revisions
The system SHALL atomically commit journal entries, checkpoint revisions and outgoing intents on capable stores.

#### Scenario: A write fails after staging a checkpoint
- **WHEN** a write fails after staging a checkpoint
- **THEN** reopening either SQL backend exposes only the previous complete revision

### Requirement: Independent execution branches
The system SHALL create a distinct run from an authorized compatible checkpoint with parent lineage and external effects disabled by default.

#### Scenario: A fork reaches a previously approved external write
- **WHEN** a fork reaches a previously approved external write
- **THEN** the parent remains unchanged and no approval or write authority transfers
