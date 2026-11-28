# workflow-graphs Specification

## Purpose

Define the scoped workflow graphs behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Typed step execution
Graphs SHALL validate input and output contracts for Rust, Python, model, agent, tool and nested-workflow tasks. Agent tasks execute directly without re-entering message ingress.

#### Scenario: Replace compatible step
- **WHEN** a compatible typed step implementation is substituted
- **THEN** downstream contract checks still succeed and malformed external JSON is rejected

### Requirement: Explicit graph control
Graphs SHALL support explicit conditional routes, parallel branches, joins keyed by branch names and bounded loops.

#### Scenario: Named join
- **WHEN** parallel branches finish in a different order
- **THEN** the join receives the same named outputs

### Requirement: Packaged Python
Python tasks SHALL invoke configured packaged functions in a separate process with pinned environment metadata, JSON validation and timeouts.

#### Scenario: Timed-out function
- **WHEN** a configured Python function exceeds its timeout
- **THEN** execution returns an error and terminates the child; separate process execution is not described as a sandbox
