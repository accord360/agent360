# agent-processors Specification

## Purpose

Enable the application to apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction.

## Requirements

### Requirement: Ordered processor decisions
The system SHALL apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction.

#### Scenario: A processor masks a field and the next denies the request
- **WHEN** a processor masks a field and the next denies the request
- **THEN** later processors cannot allow it and diagnostic output contains no masked value

### Requirement: Agent-local guardrails
Agents SHALL attach ordered input, context, model, tool and output processors directly. Built-in normalization, injection screening and sensitive data masking SHALL compose with custom processors. Required checks SHALL fail closed and per-call additions SHALL preserve mandatory safeguards.

#### Scenario: Denied input
- **WHEN** normalization runs and an input guard rejects a request
- **THEN** later stages, business model inference, tool execution and conversation writes do not run and the caller receives a safe reason

#### Scenario: Sensitive content crosses chunks
- **WHEN** a protected value spans output chunks or appears in a tool result
- **THEN** no unprocessed value reaches downstream models, observers, replay, history or telemetry and whole-response guards delay publication until safe

#### Scenario: Altered arguments
- **WHEN** a processor changes a proposed tool input
- **THEN** validation and approval apply to the final arguments and stale approvals cannot authorize dispatch

### Requirement: Ordered provider recovery
Agent execution SHALL apply ordered, bounded provider error processors before surfacing recoverable errors.

#### Scenario: Ordered provider recovery
- **WHEN** a repair matches a rejected request
- **THEN** only the first repair runs and each retry consumes budget without changing stored input or repeating tools

### Requirement: Persistence after guard decisions
Mandatory processors SHALL finish before publication and memory persistence.

#### Scenario: Persistence after guard decisions
- **WHEN** an output guard rejects a buffered reply
- **THEN** no rejected content is published or saved and no later processor overrides the denial

### Requirement: Uniform processed output
The SDK SHALL use the accepted processed message for final results, replay, emitted content and memory, including after a tool round trip.

#### Scenario: Processed stream agrees with final and saved message
- **WHEN** an output processor replaces a value spanning multiple provider chunks
- **THEN** concatenating delivered text yields exactly the final processed text and recalling the thread or reconnecting returns the same processed message once
- **AND** no original value appears in tool history, UI frames or telemetry

#### Scenario: Denial before first sensitive byte
- **WHEN** a first chunk appears safe but a later chunk completes a prohibited pattern or the guard fails
- **THEN** a whole-response guard releases zero text or object fragments and reports a safe failure without exposing raw provider content

#### Scenario: Output abort skips memory
- **WHEN** an output processor aborts after model inference
- **THEN** subsequent output processors and all memory writers for that turn have zero invocations, prior thread state is unchanged and committed external effects remain recorded

### Requirement: Configurable recovery precedence
Error handling SHALL resolve processor identities and run the first applicable repair without dropping mandatory memory recovery.

#### Scenario: Configured handler wins over matching default
- **WHEN** a custom handler replaces a default identifier and two configured handlers would request a retry
- **THEN** configured handlers retain relative order, the replaced default never runs, and only the first matching handler schedules one retry

#### Scenario: Request overrides preserve memory-specific recovery
- **WHEN** an agent with memory-specific history repair receives a request with replacement error processors
- **THEN** the effective list still contains exactly one required memory repair, a matching history failure invokes it before generic retries, and the next request sees the original agent configuration

#### Scenario: Retry budget and exposed output
- **WHEN** a provider fails after a visible delta, cancellation, exhausted quota or an exhausted call budget
- **THEN** no repair restarts the model, no tool repeats and no additional output is published

### Requirement: Processor lifecycle and utilities
The SDK SHALL scope hook state, signals, caches and background notifications to the authorized request and preserve configured order across the lifecycle.

#### Scenario: Transient model request and isolated state
- **WHEN** input, per-step, provider-request, tool and output hooks run on two concurrent requests
- **THEN** each request has independent processor state, transient prompt edits reach only the targeted inference, and the stored conversation excludes transient edits

#### Scenario: Cache and background work
- **WHEN** an authorized request hits a response cache or observes deferred work
- **THEN** current guards still run, other callers cannot read the entry, transient signals stay out of memory and only reconciled results generate completion notices
