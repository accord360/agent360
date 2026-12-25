# Platform observability

## ADDED Requirements

### Requirement: Diagnostic outcome correlation
The system SHALL attach authorized stage, duration, reason and fallback evidence to evaluation cases separately from workflow status and mark unavailable evidence explicitly.

#### Scenario: A successful turn uses fallback during exporter outage
- **WHEN** a successful turn uses fallback during exporter outage
- **THEN** the evaluation retains the workflow result and marks absent trace evidence unavailable without inferring normal behavior
