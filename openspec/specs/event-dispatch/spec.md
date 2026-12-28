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

### Requirement: Choose execution identity per triggered workflow
Every trigger binding SHALL select exactly one verified user or designated system mode for its entire run. The system SHALL bind the subject, mode, project, environment, release, trigger revision and dependency manifest at admission. Caller-supplied data, recipients, approvers and workers SHALL NOT determine or replace the effective subject.

#### Scenario: One definition behind two triggers
- **WHEN** the same agenda workflow handles a signed Slack user message and a daily schedule
- **THEN** the interactive run uses its verified user and the scheduled run uses only its designated system identity
- **AND** both retain the same workflow definition and separate trigger and subject records

#### Scenario: Reject an ambiguous admission
- **WHEN** a route lacks an explicit or provably migrated policy, specifies both modes, or a user-mode webhook or schedule lacks an authenticated user
- **THEN** admission fails before any service call even if a payload names an account or another valid connection exists

### Requirement: Bind exact saved system connections
A System-mode trigger binding SHALL explicitly select one eligible saved root connection per required Connected App and authenticated MCP server for its designated system subject, including conditional dependencies. Selection SHALL be scoped to that trigger, project and environment. No implicit default, user grant or unconfigured substitution SHALL be accepted.

#### Scenario: Daily subscriber digest
- **WHEN** a schedule selects a directory connection, an MCP server login, a Google Calendar connection through that server and a mailing connection for one designated system identity
- **THEN** the digest uses exactly these selections for all subscribers and delivery recipients provide no authority
- **AND** a parallel schedule may select other eligible connections without modifying this run

#### Scenario: Block incomplete configuration
- **WHEN** a selection is absent, ambiguous, revoked, under-scoped, foreign, of the wrong audience or owned by another subject
- **THEN** activation refuses the binding with an actionable service reason and no connection material
- **AND** a later loss of access blocks the affected operation and never requests a subscriber's authorization

### Requirement: Preserve one subject across the execution tree
The runtime SHALL carry the immutable subject through tools, skills, MCP, nested agents and workflows, fan-out, retries, approvals and resume. It SHALL recheck current access, exact account, resource and minimum scopes at use. Operational identities SHALL remain separate from service authority.

#### Scenario: Attempt to switch subject
- **WHEN** an approver resumes an agent whose nested workflow attempts to use the approver's credential or an undesignated service connection in a user run
- **THEN** the substitution is denied before the operation and the original subject remains pinned

#### Scenario: Rotate or revoke
- **WHEN** a pinned run retries after a token rotates for the same authorized saved account
- **THEN** a valid renewed lease for that account may continue with narrowed scopes
- **AND** if the account changes, a grant is revoked or a binding is edited, no alternate connection is substituted and the edit affects only new runs

#### Scenario: Resolve a user service
- **WHEN** a verified user needs Calendar and no exact authorized account can be resolved
- **THEN** the protected Calendar operation waits for the initiating user's connection or reports unavailable without trying shared or system access

### Requirement: Resolve system connections by placement
A System workflow, agent, step or tool SHALL independently inherit its immediate parent's effective choice, use the trigger root choice or select an explicitly authorized alternate system connection for each Connected App, authenticated MCP server and downstream app. The runtime SHALL freeze the resolved mapping by full placement path at admission without changing identity or broadening permission.

#### Scenario: Parent versus root
- **WHEN** the system root binds Calendar A, a nested agent selects B for the same system subject and two grandchildren choose parent and root respectively
- **THEN** the grandchildren receive B and A respectively and a sibling outside the override still receives A
- **AND** retry and approval resume retain those exact choices even if configuration changes

#### Scenario: Separate server and apps
- **WHEN** a nested workflow changes its server connection and overrides Sheets while inheriting Calendar
- **THEN** only the server and Sheets change and all three credentials are independently authorized for the pinned subject and required scopes

#### Scenario: Reject invalid changes
- **WHEN** an editor lacks assignment rights, an override targets a different subject or a required grant B is revoked during suspension
- **THEN** the offending selection or operation is denied without trying A or widening scopes
- **AND** a sibling's permitted A mapping remains unchanged

### Requirement: Restrict shared service access in user runs
User runs SHALL default to personal connections of the initiating user. Only an authorized developer's reviewed designation of one approved shared service connection for an exact path, dependency, operation and resource scope SHALL permit shared access. The runtime SHALL enforce the intersection of user permissions, current resource access, approved binding and service grant. The effective subject SHALL remain the initiating user. System runs SHALL reject every user connection.

#### Scenario: Combine personal and shared access
- **WHEN** a user reads personal Calendar and invokes a reviewed company knowledge lookup with a shared read connection
- **THEN** Calendar uses that user's grant and the lookup uses only the approved service connection within that user's permitted documents
- **AND** the audit records one subject, separate connection provenance and scoped outcomes without credentials or retrieved content

#### Scenario: Deny excess or unverifiable access
- **WHEN** a user lacks document access, the service grant lacks the scope or the adapter cannot enforce the resource restriction
- **THEN** the request fails closed and no unauthorized result, including a cached result, reaches the caller

#### Scenario: Limit the exception to its approved operation
- **WHEN** a nested tool has an approved shared lookup and a sibling, child, different operation or downstream MCP app requests access
- **THEN** each resolves independently to personal access unless it has its own exact approval
- **AND** a missing, denied or revoked personal grant cannot trigger a shared fallback

#### Scenario: Revoke while waiting
- **WHEN** an approval pauses the lookup and the shared grant or user's permission is withdrawn before retry or resume
- **THEN** the pinned choice is rechecked and the operation is blocked without switching connection, changing identity or prompting the user to repair the service account

#### Scenario: Bypass an editor
- **WHEN** a caller injects a personal account override, an unapproved shared server into User, a wildcard rule or a user-owned downstream app into System through the API or a resumed child
- **THEN** the invalid configuration or dispatch is rejected before credentials or effects are issued

### Requirement: Separate connection setup from authorization
The system SHALL persist user_connection_configs, user_connections, system_connection_configs and system_connections in separate relational tables. Each config SHALL target exactly one same-scope registered Connected App or MCP server. Setup SHALL describe the authentication method, safe parameters, references and allowed scopes separately from the principal, account, credential reference, actual granted scopes and lifecycle of each connection.

#### Scenario: Share setup across users
- **WHEN** two users authorize through one Salesforce OAuth user config
- **THEN** distinct user connection rows reference that setup and revoking one leaves the other's grant unchanged
- **AND** setup without a valid grant cannot satisfy a dependency

#### Scenario: Provision a system config concurrently
- **WHEN** a new system config has zero connections and two workers attempt to provision it
- **THEN** a database constraint permits only one row per scoped config and exactly one exists after successful provisioning
- **AND** rotation or reconnection updates the same row without duplicating access and a different selectable account requires another config

#### Scenario: Reject malformed references
- **WHEN** a config targets both or neither registry, references a missing or foreign revision, or an instance references a different scope or config family
- **THEN** relational constraints reject the write without exposing another tenant's records

#### Scenario: Revalidate a config edit
- **WHEN** an administrator changes the allowed scopes or incompatible authorization settings of a configured connection
- **THEN** reductions take effect immediately, expansion never grants new scopes automatically and incompatible access is blocked pending new authorization
- **AND** pinned operations cannot silently change accounts or acquire broader access

#### Scenario: Upgrade durable stores
- **WHEN** populated SQLite and PostgreSQL stores are upgraded twice
- **THEN** unrelated state and retained grants remain intact, no unverified grants appear and existing unresolvable selections fail closed
- **AND** neither setup nor execution records contain credentials

### Requirement: Independent schedule operation (G7)
Authorized operators SHALL be able to inspect bounded occurrence history and idempotently pause and resume individual named schedules through the SDK, HTTP and Studio. Schedule state SHALL survive restart and compatible publication.

#### Scenario: Two schedules share a workflow
- **WHEN** an operator pauses the weekday schedule twice and republishes without changing its timing
- **THEN** the weekday schedule stays paused, the weekend schedule and manual execution remain available and history identifies each trigger separately

#### Scenario: Concurrent resume
- **WHEN** two workers resume an eligible schedule during a repeated local hour
- **THEN** the configured missed-tick policy applies once per distinct UTC occurrence under the pinned subject

#### Scenario: Unauthorized operator
- **WHEN** a caller outside the schedule scope requests its history or changes its state
- **THEN** no schedule data is disclosed and no state changes

#### Scenario: Reconcile declarative timing
- **WHEN** a one-off is rearmed in the future, a recurring cadence reaches its end and a payload-only edit is published
- **THEN** only the rearmed schedule gains a new fire and payload changes preserve timing and recorded outcomes
