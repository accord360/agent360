# application-configuration Specification

## Purpose

Define the scoped application configuration behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Equivalent composition
The SDK SHALL support typed bulk configuration and incremental registration through the same duplicate-key and cross-reference validation.

#### Scenario: Equivalent startup
- **WHEN** a developer configures named agents, workflows, tools, MCP servers, surfaces, triggers and triggered workflows
- **THEN** both configuration paths produce the same validated application and custom executors remain optional

### Requirement: Independent foundation
Core SHALL remain independent of the application, runtime and default agent execution.

#### Scenario: Custom agent execution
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

### Requirement: Policy is owned by its agent

An agent SHALL declare its policy beside its execution instructions and resources.
Defaults SHALL be safe and central validation SHALL enforce surfaces, delegation,
history, memory and execution strategy from that single agent-owned source.
Bulk configuration SHALL not require a separate string-keyed policy collection.

#### Scenario: Annotated agent policy

- **WHEN** an annotated agent is registered with a policy
- **THEN** the registered agent retains that policy and shared dispatch enforces it

#### Scenario: Invalid policy reference

- **WHEN** an agent policy refers to an unregistered surface, subagent, model or workflow
- **THEN** application validation rejects the configuration before hosting

### Requirement: Host-owned channel enablement

Application host configuration SHALL enable Web/Slack transports centrally and
wire each selected transport once. Agent-owned policy SHALL only grant access to
enabled surfaces and SHALL not independently start transports or resolve their
credentials. Enabled connection references and surface/policy consistency SHALL
be validated before hosting.

#### Scenario: Permission without transport enablement

- **WHEN** an agent policy permits Slack but the host does not enable a Slack connection
- **THEN** declaring or listing that agent does not resolve Slack credentials or open a connection
