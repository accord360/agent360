# agent-evaluations Specification

## Purpose

Enable the application to record deterministic and optional model-based scores with scorer revision, explicit errors and skipped cases.

## Requirements

### Requirement: Comparable evaluation results
The system SHALL record deterministic and optional model-based scores with scorer revision, explicit errors and skipped cases.

#### Scenario: A scorer times out and another case is skipped
- **WHEN** a scorer times out and another case is skipped
- **THEN** neither appears as a low score and both counts are reported separately

#### Scenario: Comparable evaluation results succeeds
- **WHEN** a synthetic qualification case expects exactly one tool receipt and produces one
- **THEN** the deterministic scorer records a pass linked to the pinned case and release
