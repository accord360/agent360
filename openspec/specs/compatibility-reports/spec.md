# compatibility-reports Specification

## Purpose

Enable the application to classify source and target operations as verified, replaced, unsupported or unknown with version-specific evidence.

## Requirements

### Requirement: Evidence-based migration reports
The system SHALL classify source and target operations as verified, replaced, unsupported or unknown with version-specific evidence.

#### Scenario: A legacy operation has no compiled migration example or verified mapping
- **WHEN** a legacy operation has no compiled migration example or verified mapping
- **THEN** the report preserves uncertainty and makes no compatibility claim
