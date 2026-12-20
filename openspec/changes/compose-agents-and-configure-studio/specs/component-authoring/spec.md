## ADDED Requirements

### Requirement: Direct typed composition
The SDK SHALL support attaching named function tools, composing typed steps sequentially and targeting an agent by handle without positional references, manual node records or duplicate registrations. Existing explicit graph APIs SHALL remain supported.

#### Scenario: Compose a reviewed call
- **WHEN** validation is followed by a reviewed answer targeting GTM
- **THEN** the emitted graph retains stable IDs, types, effects, bounds and review checks and can resume a saved approval

#### Scenario: Incorrect step types
- **WHEN** a step cannot consume the preceding output
- **THEN** composition fails at compile time or during validation before execution

### Requirement: Agent-owned surface bindings
An agent SHALL explicitly select inbound surfaces independently of shared transport installation. The host SHALL derive permitted routes and discovery metadata from these bindings.

#### Scenario: Shared installation
- **WHEN** GTM declares Web and Slack and HR declares Web
- **THEN** HR cannot receive Slack traffic through GTM's installation and both agents remain reachable on Web

#### Scenario: Invalid wiring
- **WHEN** a required connection is unresolved or destinations are ambiguous
- **THEN** startup rejects the affected configuration before accepting traffic
