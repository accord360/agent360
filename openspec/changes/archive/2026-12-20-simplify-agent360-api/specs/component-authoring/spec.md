# Spec Delta

## ADDED Requirements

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
