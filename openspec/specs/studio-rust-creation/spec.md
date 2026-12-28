# studio-rust-creation Specification

## Purpose

Let a developer review ordinary SDK code created from Studio and build it independently of the browser.

## Requirements

### Requirement: Author an agent in Studio
Studio SHALL let an editor name an agent, select a model profile and compatible tools, and write instructions. Review SHALL show the Rust agent, Markdown prompt and project wiring together.

#### Scenario: Review an agent
- **WHEN** an authorized creator prepares a valid named agent
- **THEN** the review includes its definition, prompt, selected references and explicit registration without side effects

#### Scenario: Select multiple agent surfaces
- **WHEN** a developer selects Web and Slack on a new agent or user-message workflow
- **THEN** Studio validates both against the project, shows the selection in the preview and generates one agent with both channels and one shared message workflow that replies in the original conversation
- **AND** a new standalone agent with no surfaces stays internal, while a message workflow requires at least one surface

#### Scenario: Configure a registered agent
- **WHEN** a developer opens the agent's Surfaces tab
- **THEN** Studio shows the authorized connections and available additions for that agent, preserving the review and publish checks for each change
- **AND** a linked project can preview SDK channel choices for developer review without granting additional writer access, provisioning a transport or changing the running configuration

### Requirement: Compose a triggered workflow
Studio SHALL let a creator select a schedule, verified webhook or user message and a compatible existing workflow or new agent workflow. The editor SHALL support creating the called agent inline and show the flow before confirmation.

#### Scenario: Schedule a new agent
- **WHEN** the creator chooses a daily time and defines a new agent workflow
- **THEN** the proposed code includes the agent, trigger, workflow and complete registration with that schedule

#### Scenario: Message handling
- **WHEN** a creator connects a new agent to an enabled channel for inbound messages
- **THEN** the agent selects its message workflow and the generated reply flow sends the agent output to the conversation

### Requirement: Review before delivery
Studio SHALL distinguish generated source from the live release, show the complete change before delivery, preserve unrelated work, and require current authorization and matching source for project writes. Developer review SHALL include ownership generation or an explicit trusted regeneration and check step before use.

#### Scenario: Apply locally
- **WHEN** a local source author confirms a current review
- **THEN** the checked files appear together in the selected checkout without staging, committing or activating them

#### Scenario: Submit remotely
- **WHEN** a verified remote project permits the complete change and the author confirms
- **THEN** the source review targets the selected base without publishing a release

#### Scenario: Unsupported or conflicting checkout
- **WHEN** a project lacks write access, identifiers collide, a file changed or generation cannot safely locate the registration
- **THEN** Studio prevents the unsafe write, keeps the form available and explains the next action

### Requirement: Keep source review usable across project modes
Studio SHALL offer primary model profiles that work with the project's source build, keep provider-only alternates out of new defaults, and let an editor inspect the generated source even when automatic delivery is unavailable.

#### Scenario: Review without write permission
- **WHEN** a full-catalog editor with no writable connection selects Review Rust
- **THEN** Studio displays copyable source modules and project insertion instructions, with no apply or submission action

#### Scenario: A build declares a provider-only alternate
- **WHEN** the author chooses the primary model for a new agent
- **THEN** the alternate is excluded from both the selector and the local creation writer

#### Scenario: Retry the same remote proposal
- **WHEN** a source author retries a confirmed submission after losing the response
- **THEN** the provider returns the original review without opening another pull request

### Requirement: Enable creation without general Rust editing
The local writer SHALL support a creator role for the selected Git branch. It SHALL allow existing prompt access and reviewed additive creation with generated project registration. It SHALL deny arbitrary Rust changes, route retargeting, and creation on a different branch. The default prompt role SHALL remain unchanged.

#### Scenario: Start from the main workflow library
- **WHEN** a local creator opens Workflows or Triggered Workflows in the linked development stack
- **THEN** New triggered workflow opens the same editor and a valid proposal offers local review and apply

#### Scenario: Keep existing code protected
- **WHEN** a local creator tries to edit an existing Rust file directly or to use a review after changing branches
- **THEN** the writer rejects the operation and leaves the working tree untouched

### Requirement: Define a trigger and build a sequence
Studio SHALL let a developer configure the event first, then add, configure, reorder and remove steps in a new workflow. The editor SHALL show execution order and generate typed Rust in that order. A schedule or verified webhook MAY instead reuse a complete registered workflow. Message routes SHALL select one or more registered surfaces and include a channel-bound agent and a final reply.

#### Scenario: Compose a new workflow
- **WHEN** a developer defines a webhook, extracts a field, formats the text, calls an agent and requests approval
- **THEN** the preview and emitted Rust agree on every placement, data dependency and reviewer and the trigger points to the new workflow

#### Scenario: Reorder and validate
- **WHEN** a developer reorders or deletes a step
- **THEN** the flow and Rust reflect the edit, and incomplete steps, invalid input contracts, undeclared references and empty sequences prevent unsafe delivery

#### Scenario: Reuse typed project steps
- **WHEN** the SDK describes a reusable pure text step or the same agent is called multiple times
- **THEN** the editor can place each call independently and the SDK preserves its definition and authorization

### Requirement: Configure and check agent surfaces in Studio
Studio SHALL let an authorized operator inspect the selected agent's registered Web and Slack connections, prepare an app manifest and test readiness without sending a message. Credential changes SHALL be isolated from agent source, restricted to opted-in private deployments and activated through host startup. Studio SHALL never return saved secrets or infer end-to-end delivery from an identity check.

#### Scenario: Connect a Slack app
- **WHEN** an authorized operator selects the transport and enters the required origin for HTTP
- **THEN** Studio renders the registered agent's Slack manifest and explains installation and the required credentials
- **AND** the operator can test a bot token against Slack, review the workspace and bot identity and explicitly save the bundle to private server storage for the next matching startup

#### Scenario: Check a running surface
- **WHEN** an operator checks an attached surface
- **THEN** Studio checks the Web route and binding or authenticates the running Slack installation, reports missing prerequisites and distinguishes readiness from live delivery
- **AND** the operation does not dispatch an event, post a message, authorize a member or run a model

#### Scenario: Protect credentials
- **WHEN** the request is unauthorized, stale, points to a different installation, or uses an unsupported deployment
- **THEN** Studio blocks credential writes and keeps secrets out of responses, source generation, browser storage and diagnostics

#### Scenario: Persist credentials privately
- **WHEN** the operator saves credentials and recreates the harness with the same private volumes and transport
- **THEN** the harness authenticates and decrypts the bundle using a separately stored key and fails closed on tampering

#### Scenario: Test the agent through Slack
- **WHEN** an authorized operator starts a live Slack test and sends the supplied DM from a linked member
- **THEN** Studio distinguishes waiting, accepted ingress and Slack accepting a reply, with recovery guidance if the test fails or expires
- **AND** starting or watching a test does not post to Slack, impersonate a member or reveal other message contents

#### Scenario: A test DM cannot reach the agent
- **WHEN** a verified Slack DM contains the current test prompt as plain text or a code block
- **THEN** the check recognizes the prompt and distinguishes identity, admission and delivery failures from waiting for a verified event
- **AND** an unlinked member receives no access, retries cannot regress a delivered result and the UI offers transport-specific guidance when no event arrives

#### Scenario: Inspect a stalled check with project skills
- **WHEN** a developer requests the project's VictoriaTraces, VictoriaLogs or VictoriaMetrics diagnostics
- **THEN** the corresponding project skill can query the running Compose stack through the private harness with bounded filters and no credential output
- **AND** the findings distinguish individual trace and log evidence from aggregate operation counts

### Requirement: Author explicit workflow boundaries
The SDK SHALL provide prebuilt `START` and `END` steps and expose their definitions and placement for both new and existing graph builders. Studio SHALL list both as read-only SDK steps and use them when generating new workflow chains.

#### Scenario: Build and compile a bounded workflow
- **WHEN** a developer builds a one-step or multi-step typed chain with explicit start and end
- **THEN** it compiles to the same executable plan as the equivalent existing chain, with no additional executable tasks, step charges or editable placements

#### Scenario: Inspect the GTM example workflows
- **WHEN** a developer reads any GTM workflow definition, including the optional qualification report
- **THEN** the definition explicitly places one SDK `START` before its first executable step and one SDK `END` after all terminal paths
- **AND** conditional branches retain their original outputs, approvals and step identities and share the same `END`
