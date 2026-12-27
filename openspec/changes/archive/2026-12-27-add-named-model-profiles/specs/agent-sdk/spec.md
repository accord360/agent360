# Spec Delta

## ADDED Requirements

### Requirement: Explicit named model profiles
The SDK SHALL support explicit project.rs selection of uniquely named profiles and agent references by name. Profiles SHALL support shared defaults and independent provider binding, model ID, thinking level, generation options, directional modality needs, token and call limits and optional advisory cost and latency preferences. Credentials SHALL remain external to declarations, diagnostics and snapshots.

#### Scenario: Reuse and specialize
- **WHEN** GTM and HR derive separate names from one configuration and HR changes its thinking level
- **THEN** GTM retains its options and agents sharing the HR name resolve the same HR configuration without shared mutable state

#### Scenario: Invalid registration
- **WHEN** a project duplicates a name, references an unselected profile or sets a zero call ceiling
- **THEN** construction identifies the offending reference or field before inference

### Requirement: Evidence and effective limits
The server SHALL validate the combined hard needs of agent, profile and request against policy, supported options, transport and exact capability evidence. Preferences SHALL neither establish support nor imply price or response time guarantees.

#### Scenario: Directional evidence
- **WHEN** an agent requires image output and only image input has passed tests
- **THEN** the profile is incompatible even if its author declares both directions

#### Scenario: Insufficient evidence
- **WHEN** a required operation has unknown, unsupported, preview, declared, failed or mismatched evidence, or only offline evidence where live verification is required
- **THEN** the server rejects the binding with an operation-specific reason before provider invocation

#### Scenario: Invalid settings
- **WHEN** thinking is unsupported or the requested output exceeds a hard token limit
- **THEN** the server rejects the configuration without silently changing the requested options

### Requirement: Compatible example migration
The SDK SHALL retain direct model authoring and the migrated GTM and HR project SHALL preserve its mode-specific behavior.

#### Scenario: Live Gemini
- **WHEN** the default Gemini path resolves both agents with reviewed call limits of eight
- **THEN** both use gemini-3.1-flash-lite with Minimal thinking, 1024 output tokens and four effective calls without configuration-time inference
- **AND** selecting another supported model ID does not inherit Minimal automatically

#### Scenario: Offline fixtures
- **WHEN** fixture mode runs without credentials
- **THEN** GTM and HR retain distinct deterministic fixture/gtm and fixture/hr behavior, a ceiling of eight and no live alternatives or network calls
