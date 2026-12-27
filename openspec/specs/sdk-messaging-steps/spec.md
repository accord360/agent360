# sdk-messaging-steps Specification

## Purpose

Give SDK users reusable, discoverable reply and proactive delivery steps that preserve audience, conversation and delivery guarantees.

## Requirements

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

### Requirement: Origin-bound replies
Reply SHALL preserve the verified tenant, application, agent, installation, visibility, conversation and thread across approval, streaming and recovery. It SHALL respond once to the original DM or authorized shared thread and SHALL reject recipient overrides, visibility changes and unverified origins.

#### Scenario: Concurrent Web and Slack messages
- **WHEN** one caller contacts GTM over Web and Slack DM with matching thread labels
- **THEN** each Reply returns only through its own origin and records one response without a duplicate implicit reply

#### Scenario: Shared Slack thread
- **WHEN** an agent receives an authorized shared message in an allowed Slack channel
- **THEN** Reply posts once to its original workspace, channel and thread using group-safe content and no private conversation history or separate direct messages

#### Scenario: Refuse audience escalation
- **WHEN** a reply lacks a verified origin, the selected audience differs, the original binding was revoked, or shared visibility cannot be authorized
- **THEN** delivery fails before output without changing audience, agent, thread or surface, including for HR Slack, private Web group attempts and scheduled Reply calls

### Requirement: Capability-aware Reply delivery
All three steps SHALL emit both A2UI and plain text as one user-facing message. Routing, receipts and status SHALL remain separate, and no step SHALL select a renderer. Reply SHALL offer automatic, final-only and stream-required modes for text and A2UI. Studio SHALL expose Stream Reply as a discoverable mode and show requested and effective delivery with the reason for fallback. Only end-to-end incremental content support qualifies as streaming.

#### Scenario: Negotiate before output
- **WHEN** automatic mode has a streaming producer, compatible transport, authorized renderer and supported content
- **THEN** ordered updates form one logical reply with one completion and one final conversation record

#### Scenario: Only final delivery is available
- **WHEN** a synchronous producer, JSON-only Web client or Slack route supports final delivery alone
- **THEN** automatic mode sends one final reply, final-only never streams and stream-required fails before output even if progress indicators or event replay exist

#### Scenario: Interrupted reply
- **WHEN** a stream disconnects or is cancelled after visible output
- **THEN** the system records partial state, allows authorized replay from a known cursor where supported and never blindly follows with a second message

### Requirement: Authorized proactive delivery
Notify SHALL open one new private conversation with one authorized canonical recipient. Notify Group SHALL preflight 2–16 distinct selected recipients and open one new private conversation per person. Both SHALL reject existing conversation targets and retain the initiating principal. No shared post or implicit audience expansion is permitted.

#### Scenario: Select an explicit destination
- **WHEN** an authorized webhook supplies a linked Slack recipient
- **THEN** a new bot DM root opens with a receipt and replyable history for that recipient

#### Scenario: Daily sales digest
- **WHEN** a scheduler selects only the verified Sales roster
- **THEN** each selected user gets an independent new private thread, no other user receives it, and no channel post occurs

#### Scenario: Invalid member or unsupported route
- **WHEN** any member is duplicate, over limit, unlinked, ambiguous, outside scope, unauthorized or lacks a safe content representation or proactive transport
- **THEN** the entire request fails preflight before any send without revealing another person's identity or defaulting to a different surface

#### Scenario: Mixed results after admission
- **WHEN** one recipient succeeds and others encounter rate limiting, revoked access, permanent rejection or an uncertain result
- **THEN** the parent reports partial delivery with independently authorized child outcomes, confirmed sends remain complete, only safe retryable children may retry after their delay and uncertain sends require reconciliation

#### Scenario: Recovery without duplication
- **WHEN** a receipt exists but history persistence was interrupted or the initiating event is replayed
- **THEN** the same logical delivery restores only missing history, conflicting destination or content reuse fails and cancellation preserves recorded effects

### Requirement: Compatibility and safe inspection
The system SHALL preserve existing workflow IDs, custom definitions, implicit reply behavior for unchanged graphs, notification APIs and historical checkpoints. Preview SHALL simulate delivery without invoking external transports or mutating production history.

#### Scenario: Existing GTM and HR workflows
- **WHEN** existing graphs resume unchanged and a new workflow explicitly chooses a built-in
- **THEN** prior calls retain their original behavior and the new workflow reports its selected step, effective route, mode and outcome without exposing credentials, message bodies in telemetry or unauthorized recipient details

### Requirement: Independent presentation
All three steps SHALL emit validated A2UI and standalone plain text together, including increments. Consumers SHALL choose or replace SurfaceConverter independently of routing.

#### Scenario: Replace presentation
- **WHEN** a developer wraps or replaces either built-in converter
- **THEN** the canonical frames, recipient authorization and delivery identity remain unchanged

### Requirement: Unified Studio step library
Studio SHALL include authorized built-ins in the same list, grid, counts, filters, search and sort order as project steps. Each definition SHALL appear once per version with a Built-in badge, intent icon and audience description. Selection SHALL open read-only details with readable delivery modes, availability, usage links and inert previews.

#### Scenario: Discover and preview a reply
- **WHEN** an operator searches for Stream Reply and opens a matching definition with the keyboard
- **THEN** only Reply matches and the selected details show preview controls only there
- **AND** returning preserves the search and collection layout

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

### Requirement: Direct SDK notification webhook
The notification-test webhook SHALL bind directly to SDK Notify Group using the verified route and keyed contract for new private conversations. The SDK SHALL supply durable internal delivery. Active project discovery SHALL exclude the retired notification-batch and notification-delivery workflows and any replacement wrappers.

#### Scenario: Direct notification webhook
- **WHEN** an authorized sender submits 2–16 distinct linked recipients through notification-test
- **THEN** the SDK preflights the batch, preserves each supplied key and sends one private root per recipient with paired text and A2UI
- **AND** replay preserves receipts and only eligible failed children may retry

#### Scenario: Reject an invalid batch
- **WHEN** a sender lacks permission or any item is unauthorized, duplicate or targets an existing thread
- **THEN** the whole request fails before any delivery

#### Scenario: Retired routes
- **WHEN** a previous v1 or v2 receipt, pending run or fan-out plan is reopened
- **THEN** only its pinned release resolves the former graphs and trigger identity, while new invocations cannot select retired graphs

### Requirement: Separate application notification intent from delivery internals
Project authors SHALL specify the channel, authorized sender, recipient constraints, opt-in trigger and message intent. The SDK SHALL own route validation, private fan-out, delivery receipts and retry handling. Historical mappings SHALL stay outside active authoring and discovery.

#### Scenario: Distinguish message audiences
- **WHEN** a workflow replies to its verified origin or an authorized sender requests proactive notification of one person or a keyed group
- **THEN** Reply preserves its thread, Notify opens one authorized private root and Notify Group preflights all 2–16 distinct linked recipients before opening one private root per recipient
- **AND** no recipient becomes the initiating subject and no operation implicitly broadens the audience or changes channels

#### Scenario: Recover delivery once
- **WHEN** delivery is interrupted after a subset of recipient receipts is committed
- **THEN** successful children retain their keys and content, only eligible failures retry, ambiguous outcomes require reconciliation and no new work can select a retired delivery graph
