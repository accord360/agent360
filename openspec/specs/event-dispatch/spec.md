# event-dispatch Specification

## Purpose

Define the scoped event dispatch behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Target-aware triggered workflows
The application SHALL support Webhook, Cron and UserMessage registrations, with user-message triggered workflows keyed by trigger and addressed agent.

#### Scenario: Shared trigger
- **WHEN** Sales and HR share a user-message trigger with different triggered workflows
- **THEN** each message executes its addressed agent workflow and webhook/cron require no agent target

### Requirement: Surface dispatch
Named Web and Slack surfaces SHALL be reusable independently of agent identities and preserve reply destinations and event deduplication.

#### Scenario: Two sales surfaces
- **WHEN** a verified caller addresses Sales from Web or Slack
- **THEN** both dispatch through the same Sales workflow without implicitly linking distinct conversations

### Requirement: HTTP adapter
HTTP chat and event-stream endpoints SHALL address an agent and use common dispatch with verified caller context.

#### Scenario: HTTP chat
- **WHEN** an authenticated adapter receives a chat request for a named agent
- **THEN** the agent-specific binding is selected and execution events can be streamed

### Requirement: Application startup adapters
The SDK SHALL expose `start_api` accepting a configured API adapter and `start_cli` accepting trusted local caller configuration over the same application. API startup SHALL automatically start Axum and mount supported chat, stream, registered webhook and configured Slack ingress paths. CLI argument parsing and output SHALL remain adapter responsibilities.

#### Scenario: Local application startup
- **WHEN** the offline sales executable starts in `start-api` or `start-cli` mode
- **THEN** Web/fixture Slack or terminal messages use the same target-aware application dispatch, and terminal help, named lists and owner-scoped recorded inspection are available

### Requirement: Selectable native Rust Slack ingress
The Slack adapter SHALL support two selectable live ingress modes implemented in Rust: Socket Mode and HTTP Events with interactivity. It SHALL validate configuration for the selected installation and mode and retain a credential-free offline fixture. Socket Mode SHALL run without a companion process or local forwarding bridge.

#### Scenario: Verified HTTP delivery
- **WHEN** Slack delivers a signed event or interactive action over HTTP
- **THEN** the adapter validates the raw-body HMAC and timestamp using the signing secret, handles a valid URL challenge if present, and acknowledges an accepted delivery within Slack's response deadline

#### Scenario: Socket connection and reconnect
- **WHEN** Socket Mode is selected with an app-level token with `connections:write`
- **THEN** the Rust client obtains a temporary URL through `apps.connections.open`, opens a TLS WebSocket, acknowledges accepted envelopes by `envelope_id`, and refreshes or reconnects with bounded backoff as appropriate on disconnect or failure

### Requirement: Shared Slack acceptance
Both live ingress modes SHALL normalize deliveries through the same dispatch, verified surface-account mapping and approval authorization. Accepted work SHALL be persisted before acknowledging and processed outside the acknowledgment path. Deduplication SHALL use installation-scoped logical events or actions and survive retries and reconnects. Secrets and temporary connection URLs SHALL be excluded from telemetry.

#### Scenario: Discovered workspace and explicit member link
- **WHEN** the application connects with an installed bot token and receives a verified Slack delivery
- **THEN** it uses the authenticated workspace and resolves the Slack sender through an explicit stored surface link, without requiring workspace or sender IDs in environment settings or granting unlinked senders app permissions

#### Scenario: Duplicate event or approval
- **WHEN** Slack redelivers an accepted event or an authorized approval action
- **THEN** the adapter acknowledges the duplicate without starting another workflow or consuming a second approval decision

### Requirement: Shared native Rust Slack replies
Both live ingress modes SHALL send outbound replies through the same Rust Slack Web API client using the installation's bot token with `chat:write`. Replies SHALL use the recorded channel and thread, track delivery by logical reply, respect rate limits and reconcile ambiguous delivery before retrying.

#### Scenario: Reply after either ingress mode
- **WHEN** a workflow produces a reply to a message received through HTTP Events or Socket Mode
- **THEN** the Web API posts the reply to the original Slack channel and thread using the correct installation credentials

#### Scenario: Verify live transport separately from fixtures
- **WHEN** native Slack support is evaluated for live readiness
- **THEN** a dedicated credentialed test installation verifies inbound messages, interactive approvals and Web API replies in both modes, including Socket Mode reconnect and redelivery, independently of local fixtures


### Requirement: Application-scoped Slack connections
The agent execution API adapter SHALL resolve a distinct Slack connection for each agent
that enables Slack. Connections SHALL scope credentials, verified identity,
dispatch and reply delivery by application and agent. The adapter SHALL derive
discoverable environment settings from stable application and agent keys, with
collision detection and explicit prefix overrides.

#### Scenario: Independent app credentials
- **WHEN** two agents enable Slack
- **THEN** startup resolves separate app credentials and dispatches each delivery only through its owning agent's surface and route

### Requirement: Agent Slack manifest export
The agent execution API SHALL expose an authenticated JSON manifest endpoint for a
registered agent's own Slack connection. It SHALL use public display
metadata and only add scopes needed for supported DMs and replies. HTTP callback
URLs SHALL use a validated configured public HTTPS origin. The manifest SHALL
omit credentials and private agent instructions.

#### Scenario: Transport-specific manifest
- **WHEN** an authorized caller requests the manifest before or after connecting the Slack app
- **THEN** the HTTP configuration includes the connection's event and interactivity callback URLs, the Socket Mode configuration omits them, and unknown or Slack-disabled agents receive an error

### Requirement: Durable schedule occurrences
The system SHALL persist timezone, missed-tick policy and stable occurrence identity across worker restarts.

#### Scenario: Two workers claim the same due occurrence during a clock change
- **WHEN** two workers claim the same due occurrence during a clock change
- **THEN** only one dispatch is admitted for that identity
