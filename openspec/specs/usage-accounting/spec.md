# usage-accounting Specification

## Purpose

Enable the application to deduplicate usage by operation and compute totals from pinned price revisions with explicit unknown charges.

## Requirements

### Requirement: Versioned usage ledger
The system SHALL deduplicate usage by operation and compute totals from pinned price revisions with explicit unknown charges.

#### Scenario: An unpriced model receipt arrives twice
- **WHEN** an unpriced model receipt arrives twice
- **THEN** one usage record appears and its cost remains unknown
