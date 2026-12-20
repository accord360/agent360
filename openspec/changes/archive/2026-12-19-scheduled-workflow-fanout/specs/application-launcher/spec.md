# Spec Delta

## ADDED Requirements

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
