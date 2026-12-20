## MODIFIED Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM SHALL retain one explicit application composition index linking typed component declarations. Agent modules SHALL own prompt defaults, policy and surface selections. The example SHALL declare Web and Slack directly in src/agents/gtm.rs and Web only in src/agents/hr.rs without separate surface helpers. Workflow modules SHALL own topology and review settings. The index SHALL explicitly compose components with shared transports, storage, triggers and launch settings.

#### Scenario: Add a workflow definition
- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** the central index references its typed declaration and the workflow module shows the ordered steps and approvals

#### Scenario: Find enabled channels
- **WHEN** a developer opens agents/gtm.rs
- **THEN** the declared Web and Slack bindings are visible there while connection setup remains shared

## ADDED Requirements

### Requirement: Inspectable GTM showcase
The GTM example SHALL register executable local examples for chat, webhook and cron dispatch, routing, parallel branches, ordered iteration, nested workflows, approvals and failures without requiring outbound communication for fixture tests.

#### Scenario: Inspect and execute the showcase
- **WHEN** a developer inspects registered examples and exercises the local fixtures
- **THEN** Studio exposes their actual graph and bindings and can inspect recorded runs and traces without initiating external delivery
