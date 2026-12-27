# Spec Delta

## ADDED Requirements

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
