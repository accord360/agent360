# example-app-organization Specification

## Purpose

Provide a readable, centralized application declaration with modular executable
implementations that developers can find, test and explicitly register.

## Requirements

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

### Requirement: Reuse typed steps across workflows

The example SHALL share reusable typed step implementations while explicitly
selecting each workflow's targets, effects, transitions and approval policy.

#### Scenario: GTM and HR reuse an answer step

- **WHEN** both workflows execute
- **THEN** they use the same answer handler with separate configured targets and reviewers

### Requirement: Preserve current behavior and disclose version boundaries

The example SHALL retain lead qualification, its HR companion, current CLI/API,
Compose, per-agent Slack isolation and trusted identity behavior. Current-compatible
runs SHALL reopen. Approved package/application/env renames and graph-v2 checkpoint
changes SHALL be documented without claiming automatic migration of old state.

#### Scenario: Reopen current example runs

- **WHEN** a developer reopens a compatible GTM agents run
- **THEN** workflow selection, output, approval and attempt history remain available

#### Scenario: Keep connection ownership

- **WHEN** the example previews a manifest or accepts verified Slack ingress
- **THEN** the GTM connection uses its configured credential namespace, callbacks and explicit user links, and HR remains Web-only

### Requirement: Inspectable GTM showcase
The GTM example SHALL register executable local examples for chat, webhook and cron dispatch, routing, parallel branches, ordered iteration, nested workflows, approvals and failures without requiring outbound communication for fixture tests.

#### Scenario: Inspect and execute the showcase
- **WHEN** a developer inspects registered examples and exercises the local fixtures
- **THEN** Studio exposes their actual graph and bindings and can inspect recorded runs and traces without initiating external delivery

### Requirement: Runnable GTM SDK example

The repository SHALL demonstrate the simplified SDK in GTM Agents. Its guide
SHALL include runnable offline commands and identify opt-in network and credential requirements.

#### Scenario: GTM and HR composition
- **WHEN** a developer runs GTM Agents with the fixture provider
- **THEN** the shared host preserves the GTM and HR policies, lead validation, approvals, thread scope and Slack access restrictions without requiring a cloud key

### Requirement: Tested GTM interfaces

The GTM application SHALL use the simplified public API in runnable source
and guides. Its guide SHALL show the supported SDK and terminal paths,
including authenticated HTTP requests and responses for hosted chat.

#### Scenario: Follow the GTM guide
- **WHEN** a developer runs the documented offline CLI and HTTP chat examples
- **THEN** both reach the same agent policy, expose usable correlation identifiers and permit inspection of the resulting runs
