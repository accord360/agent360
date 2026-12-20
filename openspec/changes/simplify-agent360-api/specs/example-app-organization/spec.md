# Spec Delta

## ADDED Requirements

### Requirement: Runnable SDK migration examples

The repository SHALL demonstrate the simplified SDK in Echo Agent, GTM Agents
and Workflow Lab. Their guides SHALL include runnable offline commands and
clearly identify opt-in network and credential requirements.

#### Scenario: Echo quickstart
- **WHEN** a developer runs the existing credential-free echo demo
- **THEN** it uses the simplified agent and typed tool setup and preserves the successful run snapshot and lifecycle events

#### Scenario: GTM and HR composition
- **WHEN** a developer runs GTM Agents with the fixture provider
- **THEN** the shared host preserves the GTM and HR policies, lead validation, approvals, thread scope and Slack access restrictions without requiring a cloud key

#### Scenario: Workflow Lab
- **WHEN** a developer runs the migrated lab through its public SDK host
- **THEN** graph topology remains explicit and the existing approval, restart, inspection and scheduled digest scenarios still work offline

### Requirement: Tested interface examples

All three example applications SHALL use the simplified public API in runnable
source and guides. Each guide SHALL show the supported SDK and terminal paths,
and hosted chat examples SHALL include authenticated HTTP requests and responses.

#### Scenario: Follow the GTM guide
- **WHEN** a developer runs the documented offline CLI and HTTP chat examples
- **THEN** both reach the same agent policy, expose usable correlation identifiers and permit inspection of the resulting runs

#### Scenario: Follow a legacy guide
- **WHEN** an existing user invokes the prior demo, approval or recovery commands
- **THEN** the documented behavior remains available and the migration guide identifies the recommended equivalent
