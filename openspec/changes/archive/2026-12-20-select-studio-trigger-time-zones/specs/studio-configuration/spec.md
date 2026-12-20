# Spec Delta

## Purpose

Studio lets editors plan trigger schedules in their chosen time zone while keeping local drafts separate from registered runtime configuration.

## ADDED Requirements

### Requirement: Select a schedule time zone
Studio SHALL provide a keyboard-accessible Time zone dropdown for daily, weekly and monthly schedules and intervals with a specific first run. It SHALL list UTC first, default new plans to UTC, offer browser-supported IANA time zones and preserve previously saved selections.

#### Scenario: Start a schedule
- **WHEN** an editor opens a new daily plan on a device configured for a non-UTC zone
- **THEN** UTC is selected and supported alternatives are available without typing a zone name

#### Scenario: Save an alternate zone
- **WHEN** the editor selects America/New_York, reviews and saves the local draft, reloads Studio and reopens it
- **THEN** the summary and selection retain America/New_York and the registered UTC trigger is unchanged

#### Scenario: Reopen a legacy selection
- **WHEN** the saved identifier is absent from the browser's enumerated choices
- **THEN** Studio displays the saved identifier without silently replacing it and requires a valid choice before saving if it fails validation

#### Scenario: Use a schedule without a zone
- **WHEN** an editor chooses advanced UTC cron, a delay or an interval without a specified start time
- **THEN** Studio hides the dropdown and preserves existing scheduling semantics
