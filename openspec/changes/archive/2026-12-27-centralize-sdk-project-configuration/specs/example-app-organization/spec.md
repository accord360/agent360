# Spec Delta

## MODIFIED Requirements

### Requirement: Runnable GTM SDK example

The repository SHALL demonstrate the simplified SDK in GTM Agents. Its guide
SHALL include credential-free test commands and explain live Gemini network and credential requirements.

#### Scenario: GTM and HR composition
- **WHEN** a developer runs GTM fixture tests
- **THEN** the shared host preserves the GTM and HR policies, lead validation, approvals, thread scope and Slack access restrictions without requiring a cloud key

### Requirement: Tested GTM interfaces

The GTM application SHALL use the simplified public API in runnable source
and guides. Its guide SHALL show the supported SDK and terminal paths,
including authenticated HTTP requests and responses for hosted chat.

#### Scenario: Follow the GTM guide
- **WHEN** a developer runs the documented live CLI and HTTP chat examples
- **THEN** both reach the same agent policy, expose usable correlation identifiers and permit inspection of the resulting runs

### Requirement: Keep one concise GTM inventory
GTM SHALL explicitly select SDK and project declarations in one project file. Its only trigger-to-workflow associations SHALL be inline named trigger and workflow pairs. Agents SHALL name their channels, tools, memory, processors and profiles. Channels SHALL own transport settings. Workflow sources SHALL own placements. A project SHALL need neither an application assembly file nor a second module inventory.

#### Scenario: Review the entire GTM selection
- **WHEN** a developer inspects the project entry point
- **THEN** it contains necessary imports, declaration framing, project settings, named selections and inline pairs, with no component-local overrides, runtime conditions, loaders, configuration closures, role conversions, handlers or channel bindings
- **AND** no separate triggered workflow folder, editable destination file or reverse registration is needed and selection alone enables no listener, delivery, store provisioning or grants

#### Scenario: Select Slack once
- **WHEN** GTM references the explicitly selected Slack channel
- **THEN** the channel supplies its typed incoming message event and supports an explicit channel-local override using the selected user message type without a second Slack-specific preset
- **AND** incompatible event kinds fail validation, metadata retains each authorized usage path and no connection, grant, listener, reply or delivery occurs without independent verified activation

#### Scenario: Distinguish a trigger from its workflow destination
- **WHEN** an author explicitly selects the SDK CRON, WEBHOOK, USER_MESSAGE and USER_ACTION types, then selects named uses of the required types
- **THEN** the configured trigger owns schedule or verification settings and has no workflow destination without a `triggered_workflow(name => workflow)` pair
- **AND** a standalone `trigger(name)` cannot accept a workflow destination and selection alone activates no listener or grant

#### Scenario: Require all selections before wiring
- **WHEN** Daily Capacity references CRON and multiple independent named triggers reference WEBHOOK
- **THEN** each pair requires both a selected configured trigger and workflow plus a selected underlying SDK type, preserving each trigger's distinct settings and identity
- **AND** a missing or incompatible type, raw type used as an endpoint, missing configured use or unselected destination fails without installation or execution, including channel use without USER_MESSAGE

#### Scenario: Preserve all four existing routes
- **WHEN** the migrated project resolves daily-capacity, gtm-webhook, lead-import and discount-request
- **THEN** their destinations are capacity-plan, gtm-flow, lead-audit and discount-review respectively with existing trigger filters, identities, connection choices, durable routing keys and approval checks intact
- **AND** the opt-in notification webhook and channel messages keep their independent semantics without additional workflow pairs

#### Scenario: Reject unsafe associations before activation
- **WHEN** an endpoint is missing, unselected, wrong-kind, outside the project, input-incompatible or ambiguous, or a pair duplicates or conflicts with another active mapping
- **THEN** build reports the owning declaration and invalid reference without activating any listener or changing a release
- **AND** distinct compatible triggers can still use the same workflow with independent subject and connection policies

## ADDED Requirements

### Requirement: GTM uses standard startup
GTM SHALL match the starter one-line launch!() entry and eliminate deployment module dependencies in production and tests.

#### Scenario: Preserve operational behavior
- **WHEN** operators use demo, inspection, Slack and release commands after migration
- **THEN** demo approval and identity policies, verified Slack linking and delivery restrictions, release hashes and pinned recovery remain available
- **AND** restarting a compatible release preserves pending approvals and avoids duplicate deliveries

### Requirement: Infer SDK trigger types
Configured triggers and channels SHALL select their SDK behavior without separate built-in trigger declarations. Only configured triggers, channels and explicit pairs SHALL create project-specific routing entries.

#### Scenario: GTM registers only named triggers
- **WHEN** GTM selects daily capacity, GTM webhook, lead import, discount request and notification test
- **THEN** the SDK validates their configuration, retains all four explicit workflow destinations and resolves channel events without extra trigger registrations

### Requirement: Agent-owned memory

GTM and HR SHALL attach named memory policies directly to their agent declarations. Selecting an agent SHALL include its policy and source evidence without a standalone project memory registration.

#### Scenario: Selecting agents with distinct memory
- **WHEN** the project selects GTM and HR
- **THEN** both retain their original storage, history and thread scope with separate policy identities
