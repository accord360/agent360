## ADDED Requirements

### Requirement: Find authorized runs and conversations
Studio SHALL display a full-width runs list with search, status, source and time filters, stable sorting, refresh, reset and pagination. Conversation search SHALL respect existing caller and application boundaries without exposing message text in run summaries, telemetry or URLs.

#### Scenario: Find a conversation across pages
- **WHEN** an authorized operator searches by conversation ID or permitted message text, narrows the results and chooses an order
- **THEN** the page contains only eligible matching runs ordered before pagination, with the selected controls preserved on return from a run

#### Scenario: Restricted data
- **WHEN** a caller lacks trace access or searches another caller's messages
- **THEN** the request cannot disclose restricted runs, messages or matches

### Requirement: Inspect one run without a second sidebar
Opening a run URL SHALL show only that run in the Studio content area, with its identifiers, status, timing, diagnostics, execution, version and event evidence when available. It SHALL provide a way back to the list without requesting unrelated runs for the detail view.

#### Scenario: Open a direct link
- **WHEN** a developer opens or refreshes a run link
- **THEN** the selected detail loads independently of list data and the global Studio navigation remains available without another run list or empty selection pane

### Requirement: Chronological run observability
Studio SHALL show the selected trace's retained logs and spans together in ascending event time, provide individual log and trace inspection and distinguish measured run activity from time-aligned service-wide metrics. It SHALL retain the authorized trace boundary and distinguish unavailable data from empty results.

#### Scenario: Inspect mixed signals
- **WHEN** spans and logs arrive in different orders from the harness and Victoria stores
- **THEN** the timeline interleaves span starts and log timestamps in chronological order, keeps ties deterministic, places unknown times last and identifies related spans

#### Scenario: Compare measurements during a partial outage
- **WHEN** one store is unavailable or has no records
- **THEN** remaining signals and workflow events stay usable, missing data is explained and service metrics are never represented as attributable to the selected run
