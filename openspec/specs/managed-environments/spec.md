# managed-environments Specification

## Purpose

Enable the application to provision isolated environments with scoped backup and restore while preserving independent local execution.

## Requirements

### Requirement: Portable environment recovery
The system SHALL provision isolated environments with scoped backup and restore while preserving independent local execution.

#### Scenario: The managed control plane is unavailable during a local run
- **WHEN** the managed control plane is unavailable during a local run
- **THEN** the local run continues using valid local resources without a remote dependency

#### Scenario: Portable environment recovery succeeds
- **WHEN** an operator restores an authorized backup into an isolated target
- **THEN** the restored application can read its pinned definitions and no other tenant can access them
