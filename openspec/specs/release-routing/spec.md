# release-routing Specification

## Purpose

Enable the application to promote immutable artifact identities between environments and route new admissions independently of active work.

## Requirements

### Requirement: Immutable deployment promotion
The system SHALL promote immutable artifact identities between environments and route new admissions independently of active work.

#### Scenario: A deployment is rolled back during a running workflow
- **WHEN** a deployment is rolled back during a running workflow
- **THEN** new runs use the restored route and existing runs retain their original definition
