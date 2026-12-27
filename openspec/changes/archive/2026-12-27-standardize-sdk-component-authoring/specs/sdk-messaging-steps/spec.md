# Spec Delta

## ADDED Requirements

### Requirement: Separate application notification intent from delivery internals
Project authors SHALL specify the channel, authorized sender, recipient constraints, opt-in trigger and message intent. The SDK SHALL own route validation, private fan-out, delivery receipts and retry handling. Historical mappings SHALL stay outside active authoring and discovery.

#### Scenario: Distinguish message audiences
- **WHEN** a workflow replies to its verified origin or an authorized sender requests proactive notification of one person or a keyed group
- **THEN** Reply preserves its thread, Notify opens one authorized private root and Notify Group preflights all 2–16 distinct linked recipients before opening one private root per recipient
- **AND** no recipient becomes the initiating subject and no operation implicitly broadens the audience or changes channels

#### Scenario: Recover delivery once
- **WHEN** delivery is interrupted after a subset of recipient receipts is committed
- **THEN** successful children retain their keys and content, only eligible failures retry, ambiguous outcomes require reconciliation and no new work can select a retired delivery graph

## MODIFIED Requirements

### Requirement: SDK-owned definitions
The public Agent360 SDK SHALL provide and implement Reply, Notify and Notify Group as typed, reusable built-in steps. Assembly SHALL register each explicitly selected definition once per version, independently of placement. Authors SHALL be able to compose all three using only public SDK exports and configured routes without implementing step handlers.

#### Scenario: Discover before use
- **WHEN** an authorized operator opens Steps in an application selecting all three definitions with no messaging placements
- **THEN** each definition appears once with a visible Built-in label, stable identity, version, input and output contracts, effect, audience, content and delivery options, availability and safe disabled reasons

#### Scenario: Reuse and distinguish a custom step
- **WHEN** two workflows reference the same built-in and a project defines a step with the same display name
- **THEN** Studio groups the built-in by trusted origin, ID and version, shows only permitted usage links, labels built-in graph nodes and keeps the custom step separate

#### Scenario: Reject unsafe configuration
- **WHEN** a workflow spoofs a reserved definition, marks a send pure, binds incompatible input or guarantees two terminal replies on a path
- **THEN** assembly rejects it before ingress and Studio does not expose a source editor or live test bypass for SDK implementations

#### Scenario: Omit a built-in
- **WHEN** a project selects only Reply
- **THEN** no notification operation is installed, usable or presented as selected and a workflow that tries to use one fails validation

### Requirement: Shared delivery in the GTM example
Active GTM and HR chat workflows SHALL bind SDK Call Agent at the existing generate-response placement followed by SDK Reply. The GTM approval SHALL still gate generation. Direct generation and the GTM webhook SHALL preserve their existing non-chat behavior. Studio SHALL show active usages by SDK identity while excluding retired graphs.

#### Scenario: Resume older work
- **WHEN** a matching previous release has a pending approval, recorded receipt or admitted batch
- **THEN** it resolves its original graph version, approval identity and delivery keys without registering old steps in the active catalog or replaying finished effects
- **AND** unrelated or incompatible releases remain rejected

#### Scenario: Inspect actual step results
- **WHEN** a client inspects a verified Reply, Notify or group result
- **THEN** it reads both text and A2UI from the completed step output, per child for private fan-out, alongside the existing outcome metadata

#### Scenario: Keep active and historical placement identity
- **WHEN** Studio inspects the new chat flows and a prior generation run
- **THEN** the active placements resolve to Call Agent, each original step path and persisted schema mapping remains readable, and a retired adapter is never required in ordinary project source
