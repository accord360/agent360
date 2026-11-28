# agent-execution Specification

## Purpose

Let developers choose the first-party agent execution or author an independent agent execution
while sharing public model/tool primitives and local runtime lifecycle recording.

## Requirements

### Requirement: AgentLoop-independent authoring foundation
The public foundation SHALL expose message, model, tool, typed-tool and execution
contracts without requiring the default agent execution or SDK.

#### Scenario: Independent tool execution
- **WHEN** an independently authored executor uses a provider and typed tool through the foundation
- **THEN** it can execute directly without default agent execution or SDK configuration

#### Scenario: Invalid typed input
- **WHEN** a typed tool receives JSON that cannot deserialize into its declared input
- **THEN** it returns an error before invoking application code

### Requirement: Common runtime execution
The local runtime SHALL accept any executor using the public synchronous
execution contract and record queued, running and terminal lifecycle events.

#### Scenario: Either agent execution succeeds
- **WHEN** a default or independent executor returns an output for a new run ID
- **THEN** the runtime records the same output with succeeded status and sequences 1, 2 and 3 for queued, running and succeeded

#### Scenario: Independent executor fails
- **WHEN** an independent executor returns an error
- **THEN** the runtime records failed status and the error with no successful output

#### Scenario: Duplicate run ID
- **WHEN** a run ID already exists in storage
- **THEN** runtime creation fails without executing the supplied executor again

### Requirement: Default agent execution remains available
The convenience SDK SHALL expose default agent authoring and typed tools, and
the default agent execution SHALL preserve its bounded model/tool loop behavior.

#### Scenario: Existing CLI demo
- **WHEN** the CLI demo is run with a message
- **THEN** it invokes the echo tool and prints the same successful run snapshot format and lifecycle events

#### Scenario: Exhausted budget
- **WHEN** the default agent has no model calls remaining
- **THEN** execution returns a model call limit error, which the runtime records as a failed run
