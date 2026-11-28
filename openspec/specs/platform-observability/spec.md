# platform-observability Specification

## Purpose

Provide useful structured execution telemetry without exporting message content or sensitive identity, using one shared naming vocabulary.

## Requirements

### Requirement: Centralized optional telemetry
Implemented workflow, run, step, checkpoint, approval and dispatch paths SHALL emit structured outcomes, counts and durations through caller-installed tracing and optional metrics sinks. All names and keys SHALL be defined in core telemetry.rs.

#### Scenario: Representative run signal
- **WHEN** a workflow executes and checkpoints a step
- **THEN** a caller-installed observer receives linked workflow/step signals and operation counts/durations with no prompt, argument, credential or raw caller-ID payload

### Requirement: End-to-end trace continuity
A supported trigger flow SHALL retain one valid trace ID through dispatch, workflow, parallel branches and component tasks. Resume SHALL load propagation context separately from checkpoint/user payload and start a new child span. Independent flows SHALL get fresh IDs and metrics SHALL exclude trace IDs.

#### Scenario: Resume trace
- **WHEN** an approved workflow resumes after reopening execution storage
- **THEN** its resumed step has the same trace ID and a new span ID, while no span remains live across the pause

#### Scenario: Untrusted context
- **WHEN** ingress has no valid trusted W3C traceparent
- **THEN** a new trace context is generated rather than trusting caller payload identity
