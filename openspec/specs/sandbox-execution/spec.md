# sandbox-execution Specification

## Purpose

Enable the application to enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs.

## Requirements

### Requirement: Bounded isolated jobs
The system SHALL enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs.

#### Scenario: One job exceeds its deadline while a sibling remains active
- **WHEN** one job exceeds its deadline while a sibling remains active
- **THEN** only the offending job and its descendants terminate
