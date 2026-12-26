# Spec Delta

## ADDED Requirements

### Requirement: Compatible agent profile choices
Studio SHALL show only server-approved compatible profiles for the selected agent and configured provider in configuration and Playground. It SHALL distinguish names sharing a model ID, show effective settings and evidence scope, and explain authorized exclusions without exposing restricted entries.

#### Scenario: Empty selection
- **WHEN** the current profile is incompatible and no eligible option remains
- **THEN** Studio displays the unmet need and corrective action, disables affected tests and submission and makes no automatic substitution

#### Scenario: Bypassed selector
- **WHEN** a direct edit, test, compare, review, publication or run requests a stale, unauthorized or incompatible binding
- **THEN** server validation prevents the operation before mutation or inference and returns a safe actionable reason

### Requirement: Reviewed and pinned profile resolution
Profile definitions and references SHALL retain source provenance and existing review controls. Published versions and run pins SHALL preserve the resolved nonsecret profile identity, revision and settings.

#### Scenario: Shared definition changes
- **WHEN** a shared profile is edited
- **THEN** review shows the affected agents and effective changes, drafts leave live behavior intact and only new runs on the new published version adopt the change

#### Scenario: Resume after publication
- **WHEN** an older run resumes or retries after its profile name is reused
- **THEN** it uses its pinned configuration subject to current authorization or stops explicitly if unavailable

#### Scenario: Ambiguous legacy value
- **WHEN** two approved profiles match a historical raw model selection equally
- **THEN** historical versions retain their settings and migration to a named selection requires an explicit reviewed choice
