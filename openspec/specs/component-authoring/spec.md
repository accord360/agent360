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

### Requirement: Attach typed function tools directly

Developers SHALL be able to expose named, typed Rust parameters as tool
arguments and attach the resulting tool to an agent without defining a
separate request struct or manually assembling a schema.

#### Scenario: Pricing function
- **WHEN** a developer declares a pricing tool with a named unsigned seat count and a numeric return value
- **THEN** the tool schema contains the seat parameter and the agent can execute a valid call and return the typed result

#### Scenario: Invalid arguments
- **WHEN** a model supplies an incompatible type for a required parameter
- **THEN** the handler is never invoked and the existing tool validation error path applies

#### Scenario: Legacy and fallible handlers
- **WHEN** an application mixes existing request-struct tools and named-parameter tools returning a result
- **THEN** both can be attached explicitly and a handler error remains an execution failure

### Requirement: Composable workflow definitions

Developers SHALL be able to assemble typed steps, branches, parallel paths,
joins and approvals through one workflow declaration with access to existing
advanced graph features.

#### Scenario: Review a parallel result
- **WHEN** a workflow joins named branches and requires human review
- **THEN** the reviewer can inspect the joined result and a permitted decision resumes from the saved checkpoint without rerunning completed branches

#### Scenario: Invalid topology
- **WHEN** a workflow refers to a missing step, tool, delegate or workflow
- **THEN** validation identifies the unresolved reference before execution
