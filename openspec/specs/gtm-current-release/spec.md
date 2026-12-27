# gtm-current-release Specification

## Purpose
Keep the GTM example on its current release, preserve pending approvals across same-release restarts and protect existing installation data during rollout.

## Requirements

### Requirement: Current GTM release
The GTM example SHALL register only the current release and preserve same-release restart behavior.
#### Scenario: Resume a pending approval
- **WHEN** the v5 example restarts with a pending v5 approval
- **THEN** the original approval can complete without repeating the assessment

#### Scenario: Only current definitions are selectable
- **WHEN** a developer builds GTM with Gemini or the test fixture and refreshes Studio
- **THEN** the example registers no historical workflows, generation graphs or tool aliases
- **AND** Studio has no retired release or recovery entries
- **AND** current direct calls still return generated text without sending a channel reply

#### Scenario: Protect the existing local installation
- **WHEN** the original database volume or workspace-scoped human Slack binding cannot be verified, or retired checkpoints still require recovery
- **THEN** the operator stops before rollout and preserves the existing data and credentials
- **AND** checks that require fresh storage run only in isolated fixtures
