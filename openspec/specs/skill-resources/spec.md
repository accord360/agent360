# skill-resources Specification

## Purpose

Enable the application to bind instructions and resources to content hashes and intersect declared capabilities with grants.

## Requirements

### Requirement: Pinned skill activation
The system SHALL bind instructions and resources to content hashes and intersect declared capabilities with grants.

#### Scenario: A skill resource changes after review
- **WHEN** a skill resource changes after review
- **THEN** activation stops until the new revision is authorized
