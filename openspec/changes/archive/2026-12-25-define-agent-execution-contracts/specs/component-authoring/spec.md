# Component authoring

## ADDED Requirements

### Requirement: Schema consistency
The system SHALL derive identical schemas for equivalent builder and macro declarations.

#### Scenario: Two components declare the same canonical key
- **WHEN** two components declare the same canonical key
- **THEN** registration fails before the host serves any component
