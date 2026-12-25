# peer-interoperability Specification

## Purpose

Enable the application to discover and authorize MCP tools, ACP sessions and A2A tasks under separately tested protocol versions.

## Requirements

### Requirement: Independent protocol negotiation
The system SHALL discover and authorize MCP tools, ACP sessions and A2A tasks under separately tested protocol versions.

#### Scenario: An MCP peer advertises an unnegotiated A2A action
- **WHEN** an MCP peer advertises an unnegotiated A2A action
- **THEN** the action stays unavailable even when tool discovery succeeds
