# Workflow graphs

## ADDED Requirements

### Requirement: Pinned workflow plans
The system SHALL bind input schemas, branches, joins and nested steps to the admitted plan revision.

#### Scenario: An incompatible plan replaces one awaiting a join
- **WHEN** an incompatible plan replaces one awaiting a join
- **THEN** the original plan continues or reports incompatibility without replaying completed branches
