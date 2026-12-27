# agent-code-mode Specification

## Purpose
Let agents combine multiple authorized tools in a bounded program and resume interrupted work safely.

## Requirements

### Requirement: Scoped program execution
An agent SHALL opt into isolated TypeScript execution or a checkpointable JavaScript interpreter with an explicit tool subset per code tool, no ambient authority and enforced time, memory, call and data limits.

#### Scenario: Aggregate two results
- **WHEN** a program invokes two permitted tools and aggregates their outputs
- **THEN** the model receives a single bounded result and each invocation retains its own validation, grants and receipt

#### Scenario: Unavailable isolation or unapproved capability
- **WHEN** a backend lacks required protections or code requests host files, environment, network, another code tool or a tool outside its subset
- **THEN** the operation fails without access or fallback to the host

#### Scenario: Runaway program
- **WHEN** execution exceeds a limit or receives cancellation
- **THEN** the host terminates the program, releases resources and prevents further effects

### Requirement: Resumable interpreter
The interpreter SHALL pause at nested approval or suspension and restore compatible checkpoints under fresh authorization and remaining limits.

#### Scenario: Restart during nested approval
- **WHEN** a worker restarts after the first tool commits and a second awaits approval
- **THEN** approving the exact second call continues the original program without repeating the first call
- **AND** declining ends the program without invoking the second tool

#### Scenario: Changed continuation
- **WHEN** program, interpreter version, release or grants no longer permit restoration
- **THEN** resume fails before any additional tool call

### Requirement: Provider behavior
Code execution SHALL support bounded control flow, connected tools and remote providers through explicit capabilities.

#### Scenario: Provider behavior
- **WHEN** an isolated provider lacks the protections required by a program
- **THEN** the program is rejected before the first effect

### Requirement: Isolated bounded computation
The interpreter SHALL preserve bounded local state and enforce distinct per-program capabilities and resource budgets through every suspension.

#### Scenario: Branch after a connected tool
- **WHEN** a program selects a second connected tool based on its first result and pauses for review
- **THEN** restart restores the branch and remaining budget, checks the second tool grant again and cannot invoke a sibling program's tools
