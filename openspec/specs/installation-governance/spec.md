# installation-governance Specification

## Purpose

Enable the application to bind federated subjects to tenant roles and authenticated policy revisions with scoped audit receipts and expiring offline authority.

## Requirements

### Requirement: Federated installation policy
The system SHALL bind federated subjects to tenant roles and authenticated policy revisions with scoped audit receipts and expiring offline authority.

#### Scenario: A disconnected installation reconnects after a grant is revoked
- **WHEN** a disconnected installation reconnects after a grant is revoked
- **THEN** stale authority cannot overwrite the revocation and denied access is audited
