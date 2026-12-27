# application-launcher Specification

## Purpose

Provide a standard way to start a Rust Agent360 application from its explicit
definitions, deployment choices and trusted identity policy.

## Requirements

### Requirement: Launch from application definitions

The launcher SHALL accept the application's category collections and explicit
host policy, resolve settings and initialize the chosen in-memory, SQLite,
PostgreSQL or supplied storage capabilities. It SHALL build and validate the
application and run the selected CLI, API or provided application command. It
SHALL own the standard process runtime and adapter wiring while retaining the
existing direct startup interfaces and support for host-supplied storage and
identity.

#### Scenario: Start the GTM agents application

- **WHEN** the GTM agents executable starts its API or CLI over a configured store
- **THEN** the launcher initializes the selected backend and adapter from the same application collections, preserving workflow routing, persisted identifiers and per-caller run access

#### Scenario: Require a trusted policy

- **WHEN** a deployment starts an API or an operator links a Slack member
- **THEN** the launcher uses the application's explicit verification or linking policy and grants no permissions from an unverified request identity

### Requirement: Package layers remain independent of apps

Reusable Agent360 packages SHALL have no Cargo dependency from `packages/`
into `apps/`. Bootstrap SHALL orchestrate reusable incoming/outgoing adapters from packages.
Application consumers MAY depend on the public SDK and reusable packages.

#### Scenario: Inspect workspace dependency direction

- **WHEN** the workspace dependency graph is inspected
- **THEN** all package-to-workspace dependencies resolve to packages and applications consume reusable bootstrap and incoming/outgoing adapters through the SDK

### Requirement: Resolve independent Slack connections by mode

The launcher SHALL wire a distinct Slack app, credentials, verified
installation, manifest and routing for each Slack-enabled agent. The adapter
SHALL derive requirements from the selected connection and mode, and preserve
existing authorization, signed ingress, isolation and durable delivery.

#### Scenario: Validate the selected Slack mode

- **WHEN** the operator chooses a live Slack mode
- **THEN** Socket Mode requires the agent's bot and app tokens, and HTTP Events requires its bot token and signing secret

#### Scenario: Use offline modes

- **WHEN** the operator selects fixture, disabled or manifest preview mode
- **THEN** startup requires no Slack credentials and HTTP manifest preview requires a valid public HTTPS origin

#### Scenario: Preview a manifest before installing Slack

- **WHEN** an authorized caller requests the enabled agent's manifest in preview mode
- **THEN** HTTP mode uses the configured origin for both scoped callbacks, Socket Mode omits callback URLs, and neither preview opens a Slack connection

#### Scenario: Start agents using separate installations

- **WHEN** two agents enable Slack with different connections
- **THEN** the launcher resolves each agent's own required settings, rejects colliding names or reused credential identities, and keeps callbacks, replies and account links confined to the owning connection

### Requirement: Preserve current application operation and disclose migration boundaries

GTM agents SHALL use one bootstrap launch path for its central declaration.
Published CLI/API/Compose commands and generated settings SHALL agree with the
current application. Compatible current runs SHALL reopen; approved renamed
identifiers and graph versions SHALL be documented without claiming automatic
migration. Environment-key migration SHALL preserve credentials and unrelated values.

#### Scenario: Reopen compatible GTM agents state

- **WHEN** an operator reopens a current-compatible GTM agents run
- **THEN** its workflow, approval, attempt history and caller scope remain inspectable

#### Scenario: Inspect renamed application configuration

- **WHEN** an operator follows current application commands and environment discovery
- **THEN** the commands, generated names and callback routes match the current application and documented migration boundaries

### Requirement: Separate process bootstrap from adapters

A reusable bootstrap layer SHALL resolve declared settings, choose supplied or
configured storage, apply explicit trusted identity policy, assemble the
application and select its process mode. Incoming and outgoing adapters SHALL
own their concrete transport startup and delivery. Core/runtime SHALL remain
usable without either outer layer and reusable packages SHALL not depend on apps.

#### Scenario: Launch through the developer facade

- **WHEN** an application launches through the public SDK
- **THEN** bootstrap composes the same validated application for CLI and API modes while transport implementation remains with adapters

### Requirement: Slack manifest actions callback metadata
The launcher SHALL accept an optional public HTTPS origin for Socket Mode manifest export and include its surface interactivity request URL when supplied. HTTP exports MUST also include that URL. Socket Mode exports MUST retain Socket Mode event delivery; exports without an origin MUST retain existing behavior.

#### Scenario: Socket Mode with public callback origin
- **WHEN** a Socket Mode connection has a valid public HTTPS origin
- **THEN** its manifest includes the surface interactivity request_url, keeps socket_mode_enabled true and omits the HTTP events request_url

#### Scenario: Unsafe callback origin
- **WHEN** an origin contains credentials, a non-HTTPS scheme, path, query or fragment
- **THEN** manifest configuration fails validation without exposing credentials

### Requirement: Local development database access
The development Compose stack SHALL expose PostgreSQL on a configurable loopback-only port for host database clients. Applying that port mapping MUST preserve its named data volume and credentials. Isolated acceptance stacks MUST NOT compete for the host database port.

#### Scenario: Connect from VS Code
- **WHEN** a host client uses the published localhost port and configured database credentials
- **THEN** it can authenticate to the same database used by the application without using the Compose-only hostname

### Requirement: Launch one declared project without repeated assembly
The public SDK SHALL allow a developer to start a declared project with one entry point. The default path SHALL require no application assembly module, duplicate module list, manual environment registration, command parsing or transport setup. Generated discovery SHALL never implicitly select files, grant rights or activate live integrations.

#### Scenario: Launch a new project from the public starter
- **WHEN** a developer selects a local agent and its dependencies and starts the default server through the documented entry point
- **THEN** it serves the intended project locally under trusted access policy without provider or Slack credentials and without live sends, jobs or provisioning
- **AND** an additional file in the tree confers no registration, loading, permissions or listener

#### Scenario: Verify a selected workspace and build
- **WHEN** an operator lists projects, selects a project or generates, checks or inspects source evidence using the standard commands
- **THEN** selection and review retain their current root, workspace, revision and digest checks without starting an API, opening live stores or requiring production secrets
- **AND** an ambiguous target, unauthorized root, missing required proof or stale release binding stops the affected operation before it writes or serves anything

#### Scenario: Resolve a live deployment explicitly
- **WHEN** the operator chooses configured storage, model, Studio, channel or reporting modes
- **THEN** component declarations supply typed requirements and the deployment supplies trusted values and secret references, with missing or conflicting inputs rejected before readiness
- **AND** the same launch path preserves fixture, supplied, SQLite and PostgreSQL roles, conditional report resources and independent signed Slack modes without a second project build or a silent fallback

#### Scenario: Reopen the GTM application
- **WHEN** a compatible previous deployment restarts with a pending approval and delivery evidence
- **THEN** the selected project and authorized durable bindings restore the pinned versions and receipts without dispatching new work at boot
- **AND** CLI, default API and supported custom host agree on allowed operations and unresolved state blocks unsafe activation

### Requirement: Unified SDK project startup
The SDK SHALL use src/agent360_src/project.rs as the sole configuration entry for all project settings including server, ordered middleware, authentication, storage, model profiles and integrations. The SDK SHALL supply defaults, resolve declared runtime inputs, validate and wire selected components once and own process startup.

#### Scenario: Customize a starter
- **WHEN** an author registers separate custom implementations and overrides server and storage settings in project.rs
- **THEN** the unchanged one-line agent360_sdk::launch!(); starts the selected configuration with SDK defaults for omitted options and no developer deployment module
- **AND** authentication and integration activation still require their declared trusted inputs

#### Scenario: Ordered middleware
- **WHEN** middleware A and B are selected in that order
- **THEN** requests enter A before B and rejection by A prevents B and the handler from running

#### Scenario: Invalid composition
- **WHEN** a required reference is missing or configuration conflicts
- **THEN** startup identifies the offending setting without secrets before listeners or workers start
