# service-connections Specification

## Purpose

Enable the application to resolve renewable service grants through opaque handles and check revocation at use.

## Requirements

### Requirement: Scoped credential leases
The system SHALL resolve renewable service grants through opaque handles and check revocation at use.

#### Scenario: An OAuth grant is revoked after a lease is issued
- **WHEN** an OAuth grant is revoked after a lease is issued
- **THEN** the adapter refuses the request and no credential enters model context or logs
