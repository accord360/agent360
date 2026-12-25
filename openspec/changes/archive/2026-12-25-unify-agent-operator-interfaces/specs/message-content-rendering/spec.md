# Message content rendering

## ADDED Requirements

### Requirement: Interactive surface compatibility
The system SHALL render tool and approval events using declared surface capabilities and verify action context on submission.

#### Scenario: A user opens an expired approval on a text-only surface
- **WHEN** a user opens an expired approval on a text-only surface
- **THEN** safe text remains readable and no decision can be submitted
