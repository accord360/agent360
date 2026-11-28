# component-authoring Specification

## Purpose

Reduce repetitive Rust registration code while preserving the typed APIs and
explicit wiring available to component and application authors.

## Requirements

### Requirement: Optional shorthand for agent and tool registrations

The SDK SHALL expose optional function attributes for agents, tools, steps and
workflows, plus compatible function-like helpers for agents/tools. Helpers SHALL
use public typed registration contracts, infer input/successful-output schemas
from supported signatures and retain explicit constructor alternatives.

#### Scenario: Compose a mixed category collection

- **WHEN** an author combines macro-generated entries with manually constructed entries
- **THEN** the category exports one typed collection and the agent execution applies the same configuration and registry validation to every entry

#### Scenario: Diagnose an invalid registration

- **WHEN** an author omits a required macro argument or supplies an incompatible provider or tool handler
- **THEN** compilation fails with a diagnostic identifying the relevant argument or type contract

### Requirement: Reuse one declaration system

Authoring helpers SHALL use the established typed configuration and
registration contracts. Workflow steps, triggers, services and collection
composition SHALL remain available through ordinary Rust types and builders.

#### Scenario: Inject settings into an authored component

- **WHEN** an agent or tool uses a settings-backed factory
- **THEN** its typed declaration is discovered and resolved through the same launcher path regardless of how its registration is written

### Requirement: Callable typed functions with explicit execution choices

Annotated handlers SHALL stay directly callable and infer schemas/contracts from
their input and successful output types. Function names/docs SHALL provide
overridable metadata. Agent resources/policy and workflow topology, effects,
approvals, versions and bounds SHALL remain explicit. A workflow function SHALL
execute its graph entry, without claiming arbitrary-body translation to topology.

#### Scenario: Register an annotated component

- **WHEN** an author explicitly registers a generated companion
- **THEN** its typed handler enters the ordinary validated registry without global discovery

#### Scenario: Reject unsupported handlers

- **WHEN** a handler is async, generic, has borrowed input, lacks Result output or has an incompatible context/provider
- **THEN** compilation rejects it with a relevant signature or type diagnostic
