# Example component layout

## MODIFIED Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM SHALL group component sources by kind under `src/agent360_src/`. Agent modules SHALL own prompt defaults, policy and surface selections. Web and Slack declarations SHALL live under `surfaces/`. Workflow modules SHALL own topology and review settings. A single application index outside the component tree SHALL compose the typed declarations with shared transports, storage, triggers and launch settings.

#### Scenario: Add a workflow definition
- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** the central index references its typed declaration and the workflow module shows the ordered steps and approvals

#### Scenario: Find enabled channels
- **WHEN** a developer opens the GTM and HR agent sources
- **THEN** GTM selects Web and Slack, HR selects Web only and connection setup remains shared

#### Scenario: Browse component sources
- **WHEN** an author opens `src/agent360_src/`
- **THEN** the author sees agents, workflows, steps, tools and surfaces in sibling folders, with only components and their prompt files in those folders
- **AND** every file in agents outside prompts exports an agent

#### Scenario: Resolve Studio source paths
- **WHEN** Studio looks up a configured component source
- **THEN** its binding points to the current project file and retains the component's existing identity
