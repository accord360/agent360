# memory-summaries Specification

## Purpose

Enable the application to pin each bounded summary to source revisions and authorization scope.

## Requirements

### Requirement: Provenance-preserving compaction
The system SHALL pin each bounded summary to source revisions and authorization scope.

#### Scenario: A source is deleted while compaction runs
- **WHEN** a source is deleted while compaction runs
- **THEN** the stale summary cannot be published or served
