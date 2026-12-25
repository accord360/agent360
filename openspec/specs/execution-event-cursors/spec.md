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
