# vector-retrieval Specification

## Purpose

Enable the application to validate embedding dimensions and restrict candidates by authorized namespace before ranking.

## Requirements

### Requirement: Scoped nearest neighbors
The system SHALL validate embedding dimensions and restrict candidates by authorized namespace before ranking.

#### Scenario: A forbidden record is closer than the best permitted hit for a one-result query
- **WHEN** a forbidden record is closer than the best permitted hit for a one-result query
- **THEN** the permitted hit wins without revealing the forbidden record
