# Spec Delta

## ADDED Requirements

### Requirement: Unified SDK project startup
The SDK SHALL use src/agent360_src/project.rs as the sole configuration entry for all project settings including server, ordered middleware, authentication, storage, model profiles and integrations. The SDK SHALL supply defaults, resolve declared runtime inputs, validate and wire selected components once and own process startup.

#### Scenario: Customize a starter
- **WHEN** an author registers separate custom implementations and overrides server and storage settings in project.rs
- **THEN** the unchanged one-line agent360_sdk::launch!(); starts the selected configuration with SDK defaults for omitted options and no developer deployment module
- **AND** authentication and integration activation still require their declared trusted inputs

#### Scenario: Ordered middleware
- **WHEN** middleware A and B are selected in that order
- **THEN** requests enter A before B and rejection by A prevents B and the handler from running

#### Scenario: Invalid composition
- **WHEN** a required reference is missing or configuration conflicts
- **THEN** startup identifies the offending setting without secrets before listeners or workers start
