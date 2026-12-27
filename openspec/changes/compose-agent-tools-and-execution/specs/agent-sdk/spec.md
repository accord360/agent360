# Spec Delta

## ADDED Requirements

### Requirement: Agent-owned typed tools
Agents SHALL attach typed functions, workflows and child agents as tools with descriptions, input and output schemas, scoped context and per-use permissions. Selecting an agent SHALL include its declared dependencies and source identities without duplicate project registration.

#### Scenario: GTM shares qualification
- **WHEN** the project selects GTM, HR and lead intake without standalone qualification or processor registrations
- **THEN** GTM and intake use the same qualification definition with distinct permissions, HR cannot invoke it and source inspection points to the original files

#### Scenario: Invalid composition
- **WHEN** a binding collides, a delegation cycle exists or definitions disagree on the same identity
- **THEN** construction fails before inference and identifies the conflicting owners

#### Scenario: Invalid tool boundary
- **WHEN** arguments or a result violate the published contract
- **THEN** invalid input prevents invocation and invalid output cannot become a successful receipt, model input or final answer

### Requirement: Unified generation
The SDK SHALL expose text generation, typed structured results and streams with common memory, identity, tool policy, stop conditions and usage limits. Final object success requires matching the declared schema and Rust type after processing.

#### Scenario: Typed result after tool use
- **WHEN** a caller requests a qualification object and the model uses a tool first
- **THEN** the validated final object and usage are available in both generation and streaming modes with no duplicate tool execution

#### Scenario: Unsupported combination
- **WHEN** provider evidence does not support the requested combination and no compatible explicit formatting stage exists
- **THEN** the request fails before inference or effects

#### Scenario: Malformed final response
- **WHEN** final output is incomplete, blocked or invalid
- **THEN** no typed success or successful history entry is published and committed effects remain recorded

### Requirement: Agent reference coverage
The SDK SHALL expose Rust equivalents for agent configuration, inspection, generation options, lifecycle callbacks, client tools, model and UI projections, networks, channels, voice, skills and scorers.

#### Scenario: Agent reference coverage
- **WHEN** a caller inspects an agent or invokes an optional capability
- **THEN** resolved declarations respect its scope and unconfigured integrations fail before effects

### Requirement: Execution configuration and inspection
The SDK SHALL resolve defaults, request context, metadata, instructions, model selection, provider options, scoped skills, memory and tool selection consistently before generation and streaming.

#### Scenario: Dynamic context and compatibility getters
- **WHEN** two tenants supply different validated contexts
- **THEN** descriptions, instructions, defaults, model, metadata and authorized lists match the resolved configuration for each tenant and compatibility entry points preserve identical permissions

#### Scenario: Stop condition, fallback and usage
- **WHEN** an eligible failure selects an approved fallback before visible output and a stop predicate subsequently fires
- **THEN** both attempts count toward usage, the stop callback runs once and no later tool or model starts

#### Scenario: Client tool and separate projections
- **WHEN** an authorized client answers a client-executed tool
- **THEN** the server validates the correlated answer once, applies model and UI projections independently and rejects unsolicited answers

#### Scenario: Network and extension boundaries
- **WHEN** a supervisor routes through an agent, workflow or skill or invokes voice, scoring or channel adapters
- **THEN** each delegate receives only its selected capabilities, returns a correlated typed result and cannot exceed the parent budget

#### Scenario: Streaming an object with a formatter
- **WHEN** a tool-enabled agent uses a separate formatter
- **THEN** partial objects remain provisional, formatting has no tools and final success requires schema validation after processing
