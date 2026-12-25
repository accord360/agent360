# worker-ownership Specification

## Purpose

Enable the application to issue expiring claims with increasing fences and check ownership at every durable transition.

## Requirements

### Requirement: Fenced worker claims
The system SHALL issue expiring claims with increasing fences and check ownership at every durable transition.

#### Scenario: A suspended worker returns after another worker takes over
- **WHEN** a suspended worker returns after another worker takes over
- **THEN** only the current owner can commit or issue new effects

#### Scenario: Fenced worker claims succeeds
- **WHEN** an owner disappears after a tool receipt commits and its claim expires
- **THEN** a replacement continues from the committed revision and reuses the receipt
