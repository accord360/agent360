# browser-sessions Specification

## Purpose

Enable the application to partition cookies and sessions per run and check approval for external effects.

## Requirements

### Requirement: Isolated browser actions
The system SHALL partition cookies and sessions per run and check approval for external effects.

#### Scenario: A new run attempts to reuse a previous session and submit a form
- **WHEN** a new run attempts to reuse a previous session and submit a form
- **THEN** no previous cookies are available and submission requires fresh authority
