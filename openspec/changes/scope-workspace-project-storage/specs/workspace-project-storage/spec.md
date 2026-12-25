# Spec Delta

## Purpose

Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

## ADDED Requirements

### Requirement: Shared CLI and Studio project selection
The CLI and Studio SHALL resolve the same authorized projects, stable IDs, application targets and roots from a versioned workspace manifest. A selected project SHALL own its component tree, bindings and draft scope. A multi-project workspace SHALL require explicit selection for edits, execution and deployment. Existing standalone SDK applications SHALL remain usable.

#### Scenario: Choose Coding Agents in a monorepo
- **WHEN** a developer selects Coding Agents in either interface with GTM Agents in the same repository
- **THEN** both resolve the same project and show its own component tree and storage definitions even when component keys match
- **AND** a confirmed project edit changes only the authorized Coding Agents paths

#### Scenario: Reject ambiguous selection
- **WHEN** selection is absent at a multi-project root, the manifest contains duplicate or overlapping roots, or the requested project is unauthorized
- **THEN** the operation stops before opening stores, writing files or starting workers without disclosing inaccessible projects

#### Scenario: Switch projects during review
- **WHEN** a user switches from GTM Agents to Coding Agents or the source mapping changes after preview
- **THEN** the previous confirmation cannot be applied, the original draft stays scoped to GTM and Studio reloads only the authorized destination context

### Requirement: Project-owned storage components
Each linked project SHALL register storage specifications in `src/agent360_src/storage/` with logical roles, adapter constraints, durability, retention and binding references. Studio SHALL expose authorized storage specifications and dependencies through the component tree and the same Git review flow as other components. Connection details and stored data SHALL stay outside Git.

#### Scenario: Review a storage change
- **WHEN** an authorized editor changes the Coding Agents artifact retention policy
- **THEN** Studio shows the proposed project-relative Git diff, affected bindings and migration impact without changing GTM files or moving or deleting any data

### Requirement: Isolated storage resolution for deployed projects
The launcher SHALL verify the selected project's storage policy, capabilities and environment bindings before admission. Shared backends SHALL isolate all state by tenant, project, application and environment. A release SHALL identify its storage policy revision and logical bindings without storing secrets. Incompatible changes SHALL require an explicit migration and recovery decision.

#### Scenario: Share infrastructure without sharing project data
- **WHEN** GTM Agents and Coding Agents use the same physical backend and identical run, thread or object keys
- **THEN** neither can read, mutate, resume or delete the other's data and each reports only its own storage readiness and references

#### Scenario: Refuse incompatible storage
- **WHEN** required durability, isolation, a store binding or a compatible migration is missing on promotion or rollback
- **THEN** admission fails without switching storage, falling back to memory or disrupting other projects and the last verified deployment remains selected

#### Scenario: Recover after a project-specific change
- **WHEN** a new Coding Agents storage revision is activated while earlier runs remain pending
- **THEN** authorized continuations use their pinned compatible bindings or report that recovery is blocked, and GTM's active release, conversations and Slack receipts are unchanged
