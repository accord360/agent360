# reviewed-patches Specification

## Purpose

Enable the application to present a proposed patch against a pinned workspace revision and require explicit review before writing.

## Requirements

### Requirement: Review-bound code changes
The system SHALL present a proposed patch against a pinned workspace revision and require explicit review before writing.

#### Scenario: The workspace changes after a reviewer approves the patch
- **WHEN** the workspace changes after a reviewer approves the patch
- **THEN** application fails without partial writes and requires a refreshed review

#### Scenario: Review-bound code changes succeeds
- **WHEN** a reviewer approves the exact patch and its workspace revision remains current
- **THEN** only the approved changes are written and an audit receipt records the result
