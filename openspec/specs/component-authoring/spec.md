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

### Requirement: Direct typed composition
The SDK SHALL support attaching named function tools, composing typed steps sequentially and targeting an agent by handle without positional references, manual node records or duplicate registrations. Existing explicit graph APIs SHALL remain supported.

#### Scenario: Compose a reviewed call
- **WHEN** validation is followed by a reviewed answer targeting GTM
- **THEN** the emitted graph retains stable IDs, types, effects, bounds and review checks and can resume a saved approval

#### Scenario: Incorrect step types
- **WHEN** a step cannot consume the preceding output
- **THEN** composition fails at compile time or during validation before execution

### Requirement: Agent-owned surface bindings
An agent SHALL explicitly select inbound surfaces independently of shared transport installation. The host SHALL derive permitted routes and discovery metadata from these bindings.

#### Scenario: Shared installation
- **WHEN** GTM declares Web and Slack and HR declares Web
- **THEN** HR cannot receive Slack traffic through GTM's installation and both agents remain reachable on Web

#### Scenario: Invalid wiring
- **WHEN** a required connection is unresolved or destinations are ambiguous
- **THEN** startup rejects the affected configuration before accepting traffic

### Requirement: Origin-scoped replies
The GTM example SHALL route each reply only to the originating surface and conversation, preserving the thread where applicable. Cross-surface conversation sharing is deferred.

#### Scenario: One user contacts GTM on two channels
- **WHEN** a user has concurrent Web and Slack conversations with GTM
- **THEN** each turn replies only in its originating conversation and a Slack reply stays in its original thread

### Requirement: Durable For Each
The SDK and runtime SHALL support a For Each transition over a list or bounded integer range, executing a step or a workflow call for each item with ordered results, sequential or bounded parallel scheduling and explicit failure policy.

#### Scenario: Retry or resume
- **WHEN** an iteration fails or pauses
- **THEN** completed items keep stable indexed checkpoints, retry or approval resumes unfinished work, and the join waits for all required results

#### Scenario: Collect item outcomes
- **WHEN** the author chooses to collect errors
- **THEN** the join receives ordered success or error outcomes, retaining cancellation, graph budgets and effect reconciliation protections

### Requirement: Schema consistency
The system SHALL derive identical schemas for equivalent builder and macro declarations.

#### Scenario: Two components declare the same canonical key
- **WHEN** two components declare the same canonical key
- **THEN** registration fails before the host serves any component
