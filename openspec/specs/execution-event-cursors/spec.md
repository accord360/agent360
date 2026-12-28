# execution-event-cursors Specification

## Purpose

Give clients a safe way to reconnect and inspect committed events independently of worker execution or live provider output.

## Requirements

### Requirement: Read-only observation
An authorized observer SHALL be able to request committed events strictly after a run-scoped cursor. Opening, closing or repeating the request SHALL cause no execution, cancellation, resume or approval.

#### Scenario: Disconnected client
- **WHEN** a client reconnects after sequence 17 while sequences 18 and 19 have committed
- **THEN** the stream yields 18 and 19 in order before later events and makes zero tool or provider calls

#### Scenario: Retention gap
- **WHEN** the requested cursor predates retained history
- **THEN** the observer receives an explicit gap and an authorized snapshot recovery path without silent truncation

#### Scenario: Changed scope
- **WHEN** a cursor belongs to another run or the viewer has lost access
- **THEN** no event content or foreign run metadata is returned

### Requirement: Honest stream semantics
The transport SHALL identify which event kinds are persisted and which are transient. Partial model output SHALL never imply a committed tool call.

#### Scenario: Disconnect during generation
- **WHEN** an observer reconnects after missing unpersisted model deltas
- **THEN** the transport reports the available committed state without synthesizing the lost text

### Requirement: Follow agent output
The SDK and HTTP interface SHALL support bounded replay and live following of authorized, processed text, partial objects, tool status, human requests and terminal results. Readers SHALL distinguish provisional content, committed results and transient activity. Stopping observation SHALL leave execution running.

#### Scenario: Catch up across workers
- **WHEN** a second authorized client reconnects to another server sharing the replay store with a valid output cursor
- **THEN** it receives retained subsequent chunks in sequence and then live updates without duplicates or new execution

#### Scenario: Follow until idle
- **WHEN** a tool pauses for input
- **THEN** an until-idle reader receives the pending event and a cursor usable after the decision

#### Scenario: Expired history or revoked access
- **WHEN** retained chunks expire or the caller loses access
- **THEN** an authorized reader receives an explicit gap and snapshot path for expired content while a revoked reader receives no further data

#### Scenario: Stop the run
- **WHEN** an authorized caller explicitly cancels a running stream
- **THEN** followers see cancellation and execution starts no further calls

### Requirement: Interrupted streaming
The runtime SHALL preserve approved, already visible partial output on cancellation independently of final success.

#### Scenario: Interrupted streaming
- **WHEN** a consumer cancels after receiving a prefix
- **THEN** only that safe prefix survives once under the original message identity and no new attempt emits duplicates

### Requirement: Follow and stop across processes
Consumers SHALL distinguish a detached observation from cancellation, including across server instances and when resumable output is disabled.

#### Scenario: Owner cancels from another worker
- **WHEN** a reader detaches, reconnects and requests stop from a second worker
- **THEN** detachment alone preserves work, cancellation reaches the owner and a terminal acknowledgment prevents further publication

#### Scenario: Replay disabled
- **WHEN** the project disables resumable streams
- **THEN** ordinary generation still works and no replay journal exposes message content

### Requirement: Workflow observation and result equivalence (G3)
Direct and streaming callers SHALL receive equivalent authorized workflow outcomes including status, nested step path, visible state, pending requests and terminal output or error. Workflow streams SHALL distinguish transient progress from committed events.

#### Scenario: Disconnect during a nested wait
- **WHEN** a reader reconnects after a nested step suspended and resumed
- **THEN** it can recover committed transitions after its cursor and the same final result as inspection without starting another execution

#### Scenario: History expired
- **WHEN** a permitted reader presents an expired workflow cursor
- **THEN** the reader receives a gap and a scoped snapshot reference without reconstructed transient events

#### Scenario: Access narrows
- **WHEN** a principal loses permission to view a step before a custom progress event is delivered
- **THEN** neither that event nor its protected result fields are disclosed

#### Scenario: Recover a suspended snapshot
- **WHEN** an authorized workflow reader recovers a snapshot with pending questions
- **THEN** the corresponding state, visible prompt metadata, status and occurrence revision agree with committed events
