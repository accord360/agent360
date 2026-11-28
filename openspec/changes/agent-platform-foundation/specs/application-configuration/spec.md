# Spec Delta

## Purpose

Define the scoped application configuration behavior of the agreed Agent360 application architecture.

## ADDED Requirements

### Requirement: Equivalent composition
The SDK SHALL support typed bulk configuration and incremental registration through the same duplicate-key and cross-reference validation.

#### Scenario: Equivalent startup
- **WHEN** a developer configures named agents, workflows, tools, MCP servers, surfaces, triggers and bindings
- **THEN** both configuration paths produce the same validated application and custom executors remain optional

### Requirement: Independent foundation
Core SHALL remain independent of the application, runtime and default harness.

#### Scenario: Custom harness
- **WHEN** a developer implements a core Executor
- **THEN** it remains usable directly and through runtime without application-root configuration

### Requirement: MCP server naming
Public configuration SHALL use mcp_servers and incremental registration SHALL use register_mcp_server, keeping registered external tool servers distinct from local tools.

#### Scenario: MCP registration
- **WHEN** an application configures an MCP adapter under mcp_servers
- **THEN** the same server is discoverable via mcp_servers() and usable by explicitly named server/tool calls

### Requirement: Runnable example configuration
Each supplied example application SHALL include a safe `.env.example` covering supported environment settings and explain explicit process-environment loading without claiming automatic dotenv support.

#### Scenario: Configure an offline example
- **WHEN** a developer follows the example's environment instructions
- **THEN** the documented offline command uses only supported settings and needs no real credentials

### Requirement: Compose development stack
Root Compose SHALL start the current example API with a healthy private
PostgreSQL dependency and persistent data volume. It SHALL keep the offline
one-shot example separately runnable. An optional HTTPS tunnel SHALL forward
only the signed Slack callback routes for the configured agent.

#### Scenario: Recreate the example API
- **WHEN** a developer recreates the Compose containers using the same project volume
- **THEN** the Rust API becomes healthy and previously recorded runs remain available
