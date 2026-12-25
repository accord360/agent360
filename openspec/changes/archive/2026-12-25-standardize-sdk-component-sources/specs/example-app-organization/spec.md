# Spec Delta

## MODIFIED Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM SHALL group component sources by kind under `src/agent360_src/`. Agent modules SHALL own prompt defaults, policy and surface selections. Web and Slack declarations SHALL live under `channels/` and preserve their runtime surface IDs. Workflow modules SHALL own topology and review settings. `project.rs` SHALL compose typed component exports. The host outside the tree SHALL supply launch settings and authorized bindings.

#### Scenario: Add a workflow definition
- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** the project references its typed declaration and the workflow module shows the ordered steps and approvals

#### Scenario: Find enabled channels
- **WHEN** a developer opens the GTM and HR agent sources
- **THEN** GTM selects Web and Slack, HR selects Web only and connection setup remains shared

#### Scenario: Browse component sources
- **WHEN** an author opens `src/agent360_src/`
- **THEN** the author sees agents, workflows, steps, tools and channels in sibling folders, with each definition owning its associated inputs
- **AND** every file in agents outside prompts exports an agent

#### Scenario: Resolve Studio source paths
- **WHEN** Studio looks up a configured component source
- **THEN** its binding points to the current project file and retains the component's existing identity

### Requirement: Explicit typed application composition

Each project component SHALL construct its typed export through the public SDK.
Application assembly SHALL use those exports and shared bootstrap. Duplicate identifiers
and unresolved agent, workflow, policy or trigger references SHALL fail validation.
A dedicated triggers/ or services/ category collection SHALL not be required.

#### Scenario: Extend the application

- **WHEN** an author adds a component registration to the central declaration
- **THEN** the executable enters the validated registry without implicit global inventory

#### Scenario: Reject invalid references

- **WHEN** a declaration supplies a duplicate key or unregistered reference
- **THEN** startup rejects the application with a diagnostic

#### Scenario: Wire storage services

- **WHEN** the application launches with a configured or supplied backend
- **THEN** bootstrap invokes the registered storage component with approved bindings to build or validate the selected store and supply run, conversation, memory and Slack state capabilities
- **AND** the host manages lifecycle and authorized access without duplicating the component's provider policy or opening an additional store
