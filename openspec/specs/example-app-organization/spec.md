# example-app-organization Specification

## Purpose

Provide a readable, centralized application declaration with modular executable
implementations that developers can find, test and explicitly register.

## Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM agents SHALL keep executable agent, workflow-entry, reusable-step, tool and
integration implementations in responsibility-based modules. One application
configuration index SHALL show agents, models/providers/tools, agent-owned policies,
workflow topology, surfaces/connections, triggers/triggered workflows, storage,
runtime and launch settings. Configuration SHALL not require redundant definition
wrappers, implicit discovery or scattering policy across a string-keyed map.

#### Scenario: Add a workflow definition

- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** its explicit registration and topology are visible in the central application declaration without placing the handler body there

### Requirement: Explicit typed application composition

Application assembly SHALL use typed registration outputs and supplied storage
capabilities through the public SDK and shared bootstrap. Duplicate identifiers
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
- **THEN** bootstrap provides distinct run, conversation, memory and Slack state capabilities without making the application own storage construction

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
