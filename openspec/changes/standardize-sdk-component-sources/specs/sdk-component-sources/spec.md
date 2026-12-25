# Spec Delta

## Purpose

Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

## ADDED Requirements

### Requirement: Complete GTM component ownership
GTM and newly scaffolded projects SHALL place every project-owned component definition and portable default beneath `src/agent360_src/`. Studio SHALL expose every authorized project definition by kind, stable identity, source location and usage with a reviewed edit path. The host MAY assemble registrations and resolve environment resources outside that directory. Secrets and runtime payloads SHALL remain excluded.

#### Scenario: Compare a built GTM harness with Studio
- **WHEN** a developer inspects the fully authorized catalog for a GTM fixture build
- **THEN** every project registration resolves to a declared source owner in the tree, including prompts, model choices, limits, triggers, routes, notifications, surfaces, tools, workflow steps and portable settings
- **AND** every non-prompt agent module exports an agent, shared and inline steps identify their true owners, and system-managed resources are distinguished from project files

#### Scenario: Extend the SDK project
- **WHEN** a project registers an additional kind such as a skill or sandbox policy
- **THEN** its authorized definition and review path appear in Studio without a hard-coded five-kind filter, while unmapped or ambiguous ownership fails project validation before a write or deployment

#### Scenario: Edit project-owned harness behavior
- **WHEN** an authorized editor changes a trigger destination or approved model setting in Studio
- **THEN** review identifies the canonical file under the component root and any required wiring changes, preserves unrelated sources and never exports live connection values
- **AND** rebuilding the reviewed tree activates the new definition only through the selected deployment process

### Requirement: Component edits remain portable
Every linked project edit SHALL resolve to a typed source operation with explicit owners and affected paths. The system SHALL cover registered agent, workflow, step, tool, surface, trigger, storage, skill and sandbox policy definitions. Unsupported operations SHALL remain read-only or draft-only with a reason. Runtime job state, secret values and resolved connections SHALL never be exported as portable definitions.

#### Scenario: Change a tool assignment or restore an agent
- **WHEN** an editor changes a registered agent-tool pair or restores an earlier configuration
- **THEN** Studio previews the corresponding project changes and routes them through local apply or remote review without mutating active database overrides

#### Scenario: Create a new definition
- **WHEN** an editor creates a supported SDK component
- **THEN** the plan includes the source definition, explicit registration, required references and source map update as one reviewed change
- **AND** a browser-only plan or missing registration cannot appear as a runnable component

#### Scenario: Rename or retire a shared definition
- **WHEN** a rename or retirement would leave a dangling reference, alter another owner's file without permission or overwrite an independent edit
- **THEN** the planner rejects the entire write and preserves the draft and every affected file

#### Scenario: Missing resource writer
- **WHEN** a registered sandbox policy or skill has no safe writer
- **THEN** Studio can show its authorized specification and explains why editing is unavailable without inventing a source file or applying an override

### Requirement: Preserve GTM behavior during migration
The GTM fixture SHALL preserve registered behavior during relocation of its project-owned declarations.

#### Scenario: Migrate the existing GTM layout
- **WHEN** the reviewed migration moves portable defaults, model and trigger declarations into the component tree
- **THEN** a clean fixture build preserves the effective definitions, routing, agent isolation and prior run recovery with updated source paths
- **AND** an independent old default or an unresolved project owner prevents promotion
