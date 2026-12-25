# typed-classification Specification

## Purpose

Enable the application to validate labels against the declared set and return explicit abstention when confidence is insufficient.

## Requirements

### Requirement: Constrained classification
The system SHALL validate labels against the declared set and return explicit abstention when confidence is insufficient.

#### Scenario: The model emits an unknown label
- **WHEN** the model emits an unknown label
- **THEN** no delegate is selected and the caller receives a typed invalid result
