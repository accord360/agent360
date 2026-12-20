## MODIFIED Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM SHALL retain one explicit application composition index linking typed component declarations. Agent modules SHALL own prompt defaults, policy and surface selections. Workflow modules SHALL own topology and review settings. Reusable implementations SHALL live under agents/, workflows/, workflows/steps/, tools/, surfaces/ and connections/ by responsibility. The index SHALL compose these with storage, triggers and launch settings without duplicating policy or relying on implicit discovery.

#### Scenario: Add a workflow definition
- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** the central index references its typed declaration and the workflow module shows the ordered steps and approvals

#### Scenario: Find enabled channels
- **WHEN** a developer opens agents/gtm.rs
- **THEN** the declared Web and Slack bindings are visible there while connection setup remains shared
