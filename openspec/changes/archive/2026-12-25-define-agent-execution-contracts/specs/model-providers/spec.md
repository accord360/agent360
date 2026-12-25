# Model providers

## ADDED Requirements

### Requirement: Operation negotiation
The system SHALL resolve model-specific input, tool, streaming and structured output support against versioned adapter evidence.

#### Scenario: A chat model lacks a required image option
- **WHEN** a chat model lacks a required image option
- **THEN** the request fails as unsupported before transport

### Requirement: Native provider deltas
The system SHALL deliver bounded text and structured deltas in order and validate complete tool batches before dispatch.

#### Scenario: A stream is cancelled midway through a tool argument
- **WHEN** a stream is cancelled midway through a tool argument
- **THEN** the consumer sees cancellation and the incomplete call never executes

#### Scenario: Native provider deltas succeeds
- **WHEN** an authorized provider sends a complete validated tool call in three fragments
- **THEN** the agent assembles one call and emits one correlated completion
