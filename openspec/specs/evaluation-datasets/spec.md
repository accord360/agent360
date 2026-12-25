# evaluation-datasets Specification

## Purpose

Enable the application to version sanitized cases, expected outcomes, release and scoring configuration for reproducible experiments.

## Requirements

### Requirement: Immutable experiment inputs
The system SHALL version sanitized cases, expected outcomes, release and scoring configuration for reproducible experiments.

#### Scenario: An operator edits a dataset after a run begins
- **WHEN** an operator edits a dataset after a run begins
- **THEN** the running experiment keeps its pinned inputs and the next revision is independently addressable
