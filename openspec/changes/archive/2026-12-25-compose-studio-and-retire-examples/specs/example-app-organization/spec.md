## REMOVED Requirements

### Requirement: Runnable SDK migration examples
**Reason**: Echo and Workflow Lab are retired.
**Migration**: Use the SDK quickstart or GTM fixture guide.

### Requirement: Tested interface examples
**Reason**: Only GTM remains supported.
**Migration**: Use the GTM public API smoke check.

## ADDED Requirements

### Requirement: Runnable GTM SDK example

The repository SHALL demonstrate the simplified SDK in GTM Agents. Its guide
SHALL include runnable offline commands and identify opt-in network and credential requirements.

#### Scenario: GTM and HR composition
- **WHEN** a developer runs GTM Agents with the fixture provider
- **THEN** the shared host preserves the GTM and HR policies, lead validation, approvals, thread scope and Slack access restrictions without requiring a cloud key

### Requirement: Tested GTM interfaces

The GTM application SHALL use the simplified public API in runnable source
and guides. Its guide SHALL show the supported SDK and terminal paths,
including authenticated HTTP requests and responses for hosted chat.

#### Scenario: Follow the GTM guide
- **WHEN** a developer runs the documented offline CLI and HTTP chat examples
- **THEN** both reach the same agent policy, expose usable correlation identifiers and permit inspection of the resulting runs
