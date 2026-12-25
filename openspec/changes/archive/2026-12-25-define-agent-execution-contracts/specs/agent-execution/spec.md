# Agent execution

## ADDED Requirements

### Requirement: Bounded turn outcomes
The system SHALL enforce shared deadlines and call budgets across model and tool steps and return typed finish reasons and validated output.

#### Scenario: A tool consumes the remaining turn budget
- **WHEN** a tool consumes the remaining turn budget
- **THEN** the result reports budget exhaustion without another model request

### Requirement: Authorized tool receipts
The system SHALL check allowlists, batch identifiers, schemas and required argument-bound approvals before effects and validate outputs before reuse.

#### Scenario: Approved arguments change before dispatch
- **WHEN** approved arguments change before dispatch
- **THEN** the old approval cannot authorize the call and no batch effect starts
