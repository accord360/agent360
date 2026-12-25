# run-control Specification

## Purpose

Let authorized users stop runs and enforce execution deadlines while preserving completed effects and recorded history.

## Requirements

### Requirement: Shared execution cancellation and deadlines
The harness SHALL propagate provider-independent live cancellation and absolute deadlines through graph, agent, tool and model execution. Deadlines SHALL NOT be extended by resume. Stop SHALL prevent further work after observation and preserve completed effects and their history.

#### Scenario: Stop between tools
- **WHEN** cancellation arrives during one tool in a batch
- **THEN** its completed result is retained and subsequent tools/model calls are not started

#### Scenario: Pending model HTTP
- **WHEN** a built-in provider is waiting for headers or body and control stops
- **THEN** local waiting terminates promptly with a distinct stop reason and no automatic retry

### Requirement: Durable authorized terminal control
Root workflow cancellation SHALL be durable and owner/operator authorized. Queued, active and approval-paused runs SHALL observe cancellation/deadline. Cancelled results SHALL remain terminal on replay/restart, distinguish deadline expiry, and preserve prior outputs. Synchronous custom code SHALL be documented as cooperative.

#### Scenario: Resume after deadline or cancellation
- **WHEN** a queued/paused run is resumed after its persisted deadline or cancellation request
- **THEN** no new task starts, it becomes cancelled with its reason and later resume does not replay effects

#### Scenario: Unauthorized cancellation
- **WHEN** another unprivileged caller requests cancellation
- **THEN** no cancellation state or active handle is changed

### Requirement: Surface Stop and terminal activity cleanup
API/CLI SHALL expose authorized run cancellation; live SSE SHALL identify the run early. Slack native Stop SHALL be subscribed and verified against installation/user and exact pending work. Duplicate Stop deliveries SHALL target the same snapshotted runs, never later turns. Thinking SHALL leave processing on Stop/terminal deadline/success/failure; cancellation notices SHALL NOT claim rollback of completed effects.

#### Scenario: Native Slack Stop
- **WHEN** a verified linked owner presses Stop for an active agent thread
- **THEN** matching root runs receive cancellation, native thinking is cleared and terminal delivery uses a truthful idempotent stopped notice

#### Scenario: Retried old Stop
- **WHEN** the same Stop event is delivered after a new turn begins
- **THEN** only previously snapshotted run IDs are targeted

### Requirement: Revocable grants
The system SHALL bind grants to principal, action, resource and expiry and recheck each mutation and subscription emission.

#### Scenario: A viewer loses access during an open subscription
- **WHEN** a viewer loses access during an open subscription
- **THEN** the stream closes before the next payload and subsequent commands are denied
