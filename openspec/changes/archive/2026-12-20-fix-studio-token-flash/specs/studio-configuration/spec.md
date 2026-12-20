# Spec Delta

## ADDED Requirements

### Requirement: Studio waits for initial session discovery

Studio SHALL withhold token entry during server rendering and pending initial catalog discovery and SHALL preserve credential entry when a connection is needed.

#### Scenario: Existing session reloads

- **WHEN** a reload resolves to an application catalog or managed discovery
- **THEN** Studio shows a loading status followed by the corresponding workspace without displaying token entry

#### Scenario: Session unavailable

- **WHEN** initial discovery rejects for an absent or expired session
- **THEN** Studio offers the existing token connection form

#### Scenario: Explicit disconnect

- **WHEN** a connected user successfully disconnects
- **THEN** Studio offers connection again
