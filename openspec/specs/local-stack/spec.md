# local-stack Specification

## Purpose

Provide a local GTM development stack with private Studio access, persistent application data and Slack-only HTTP ingress.

## Requirements

### Requirement: Local profiles
The full profile SHALL include Postgres, GTM API, Slack tunnel validation, ngrok and Studio on 127.0.0.1:3000 and wait for the GTM API.
Both full and gtm-agents SHALL include example-gtm-agents-postgres, example-gtm-agents-harness and example-gtm-agents-studio-web. Both profiles SHALL include slack-tunnel-check and ngrok, with HTTP mode and only HTTPS POSTs to GTM events and interactivity allowed through the tunnel. The offline demo remains opt-in.
#### Scenario: Local connection
- **WHEN** the API is healthy and Studio starts
- **THEN** both profiles publish Studio at 127.0.0.1:3000 and the harness at 127.0.0.1:8000 by default. Studio and ngrok reach the harness internally on port 3600.

### Requirement: Example inventory
Cargo SHALL retain only GTM under apps/examples.
#### Scenario: Build workspace
- **WHEN** Cargo resolves the locked workspace
- **THEN** neither Echo Agent nor Workflow Lab is required

### Requirement: Private Studio access
Both GTM profiles SHALL support reusable Studio login over a private socket and keep administrative access off the ordinary API and ngrok.
#### Scenario: Configured developer
- **WHEN** a developer supplies a valid distinct Studio token from the shell or ignored .env
- **THEN** the shell takes precedence and Studio accepts it without logging or returning the token
#### Scenario: Generated developer credential
- **WHEN** the configured credential is absent or empty
- **THEN** the harness creates a private project token once, retains it across restarts and prints a local retrieval command
#### Scenario: Invalid token
- **WHEN** a token is malformed or equals the chat credential
- **THEN** startup fails with a redacted explanation

### Requirement: Resolve runnable projects before generation
Setup SHALL identify runnable SDK applications without loading their code. It SHALL support a standalone project and direct children of `apps/examples/` in a monorepo. A versioned Agent360 workspace SHALL use the existing authorized inventory and explicit selection rules. A lone standalone example SHALL require no additional manifest or project flag.

#### Scenario: One example in the Agent360 repository
- **WHEN** setup runs at this repository root without a project argument
- **THEN** it selects `apps/examples/gtm-agents`, displays `gtm-agents` and retains the registered standalone application identity `gtm-agents-demo`
- **AND** it ignores the category README, Studio, CLI and library crates

#### Scenario: Standalone project
- **WHEN** a developer runs setup from a supported standalone application directory outside a monorepo
- **THEN** the build context, application files and configuration resolve from that project without requiring an `apps/examples` parent

#### Scenario: Multiple applications
- **WHEN** more than one project is possible and no selection is supplied
- **THEN** an interactive developer can select one or several authorized IDs and a noninteractive invocation fails with repeatable `--project` guidance before writing files
- **AND** only an explicit, valid selection becomes the saved set

#### Scenario: Invalid or restricted discovery
- **WHEN** a requested ID is missing, repeated or unauthorized, roots overlap or escape the checkout, a binding is stale, or required project metadata is missing
- **THEN** setup fails without exposing inaccessible projects, writing partial configuration, running build scripts or starting services
- **AND** a failed workspace authorization cannot fall back to directory scanning

### Requirement: Generate a reviewable Compose stack
Setup SHALL generate `docker-compose.yaml` and versioned `studio.toml` in the chosen directory. The saved setup SHALL identify the source root, projects, stack namespace and required configuration references. Compose SHALL include one Studio service, each selected project's runtime and all required dependencies with health checks, scoped networks, persistent volumes and correct build and mount paths.

#### Scenario: Prepare the GTM stack
- **WHEN** a developer sets up GTM with default local services
- **THEN** the generated file defines Studio, GTM harness, PostgreSQL, telemetry initialization and VictoriaLogs, VictoriaTraces and VictoriaMetrics
- **AND** Studio can reach the private admin socket, the harness can reach its database and telemetry, and published ports bind to loopback
- **AND** neither a public tunnel, an offline demo nor a writable checkout is enabled by default

#### Scenario: Separate setup location
- **WHEN** the setup directory is outside the monorepo and either path contains spaces
- **THEN** Docker Compose resolves the workspace build context, project Dockerfile, required SDK files and project bindings against the intended checkout
- **AND** no generated file embeds provider keys, Slack credentials, access tokens, database passwords or personal registry credentials

#### Scenario: Preserve edits and state
- **WHEN** identical setup inputs are supplied again
- **THEN** the generated files and volume identities remain stable
- **AND** if a destination file is user-owned, edited or unsafe, setup refuses to overwrite it and explains how to choose a clean location without modifying the original

### Requirement: Start the selected projects
`agent360 studio start` SHALL start the generated Compose stack in detached mode for the saved selection or a nonempty subset supplied via repeated `--project ID`. It SHALL validate source identity, setup integrity, Compose support, required inputs and port allocations first. It SHALL neither rewrite the saved selection nor start unrelated projects, publish changes or delete existing state.

#### Scenario: Two commands from a fresh GTM checkout
- **WHEN** the required build access and provider configuration are available and the developer runs `agent360 studio setup` followed by `agent360 studio start`
- **THEN** the CLI builds or reuses the required images, starts dependencies in readiness order and reports success with Studio at `http://127.0.0.1:3000` and the GTM public API at `http://127.0.0.1:8000` by default
- **AND** the developer can authenticate and inspect the GTM catalog without a manual Compose command or extra project selection

#### Scenario: Start part or all of a saved workspace
- **WHEN** a setup contains two selected projects and the developer starts just one by ID
- **THEN** only that project's services and necessary shared dependencies start and Studio offers only that launch's selected targets
- **AND** a later unqualified start can bring up both with isolated data, credentials, admin connections and distinct host ports

#### Scenario: Repeat a launch
- **WHEN** a developer starts the same selection again
- **THEN** the CLI reuses the existing stack, preserves stored identities, conversations and reviews, and does not create duplicate services or reset volumes

#### Scenario: Refuse an unsafe launch
- **WHEN** a requested project was never configured, the checkout identity changed, a required input is missing or a port belongs to another stack
- **THEN** startup exits nonzero before Compose changes services, explains the corrective action and leaves the other stack intact

#### Scenario: Partial failure
- **WHEN** a build fails, initialization fails or a required endpoint misses the readiness deadline
- **THEN** startup exits nonzero with the affected service and project, reports any services already running and gives a retry or diagnostic command without leaking secrets or discarding data

### Requirement: One repository Compose file
The repository stack SHALL support ordinary, read-only discovery and linked local operation from docker-compose.yaml without Studio override files. Existing project data and private connector volumes SHALL retain their identities.

#### Scenario: Opt into local editing
- **WHEN** a developer enables linked operation and the local connector profile on the full stack
- **THEN** the private reader and writer run without host ports and Studio has only read-only socket mounts
- **AND** an ordinary unlinked launch requires no repository grant or writable checkout
