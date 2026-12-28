# Spec Delta

## ADDED Requirements

### Requirement: Independent schedule operation (G7)
Authorized operators SHALL be able to inspect bounded occurrence history and idempotently pause and resume individual named schedules through the SDK, HTTP and Studio. Schedule state SHALL survive restart and compatible publication.

#### Scenario: Two schedules share a workflow
- **WHEN** an operator pauses the weekday schedule twice and republishes without changing its timing
- **THEN** the weekday schedule stays paused, the weekend schedule and manual execution remain available and history identifies each trigger separately

#### Scenario: Concurrent resume
- **WHEN** two workers resume an eligible schedule during a repeated local hour
- **THEN** the configured missed-tick policy applies once per distinct UTC occurrence under the pinned subject

#### Scenario: Unauthorized operator
- **WHEN** a caller outside the schedule scope requests its history or changes its state
- **THEN** no schedule data is disclosed and no state changes

#### Scenario: Reconcile declarative timing
- **WHEN** a one-off is rearmed in the future, a recurring cadence reaches its end and a payload-only edit is published
- **THEN** only the rearmed schedule gains a new fire and payload changes preserve timing and recorded outcomes
