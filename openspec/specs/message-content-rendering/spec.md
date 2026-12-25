# message-content-rendering Specification

## Purpose

Make one portable content contract safe to render across Web and Slack for private and shared replies and proactive notifications.

## Requirements

### Requirement: Replaceable converters
The SDK SHALL expose a public A2UI converter interface before shipping React Web and Slack implementations. Developers SHALL be able to choose, wrap and replace a converter independently for each surface without editing a step. Converters SHALL receive validated A2UI and opaque action bindings without credentials or recipient routing authority. Conversion SHALL require no LLM.

#### Scenario: Swap the converter
- **WHEN** two consumers convert the same step output with built-in or developer converters
- **THEN** presentation may differ but the canonical A2UI, authorization, destination and delivery identity are unchanged

### Requirement: Shared typed content
All three SDK messaging steps SHALL accept existing plain text and explicitly tagged A2UI 1.0 content with a safe accessible text alternative. Reply modes that permit streaming SHALL accept incremental A2UI. Studio SHALL expose the same options, validation and surface-specific preview without delivery.

#### Scenario: Preserve text
- **WHEN** a caller supplies an ordinary string including a JSON-looking string
- **THEN** it becomes a literal A2UI Text component with no automatic UI interpretation, including cumulative text updates during streaming

#### Scenario: Reuse content across steps
- **WHEN** an author uses the same supported card with Reply, Notify and Notify Group
- **THEN** each validates the same payload, resolves a representation per authorized destination and keeps rendering state independent between conversations and recipients

### Requirement: Validate a bounded A2UI profile
The SDK and runtime SHALL validate against pinned official version 1.0 message and Basic Catalog schemas and a documented narrower profile. The profile SHALL support createSurface, updateComponents, updateDataModel and deleteSurface, Card, Column, Row, Text and allowlisted Button events, bounded local data references and literal values. It SHALL reject remote resolution, untrusted catalogs, arbitrary functions, executable content and unsafe actions.

#### Scenario: Reject invalid input
- **WHEN** a payload has an unknown version, invalid schema, conflicting identity, cyclic graph, unresolved final reference, out-of-scope data access or exceeds configured limits
- **THEN** the operation fails with a safe reason before delivery or before applying the invalid stream update, without displaying raw protocol data or executing code

#### Scenario: Scope UI identity
- **WHEN** two recipients receive the same logical surface ID or an update addresses another recipient's surface
- **THEN** state and callback identities are scoped per delivery and unauthorized cross-surface mutations fail

### Requirement: Surface conversion and fallback
The built-in React Web converter and its consumer SHALL render supported components natively with accessible controls. The built-in Slack converter SHALL convert supported content to safe Block Kit layouts with accessible top-level text. Renderers SHALL validate destination limits before delivery and preserve required meaning, authorization and interaction semantics.

#### Scenario: Equivalent card
- **WHEN** a card contains a lead summary and an authorized View details action
- **THEN** Web renders a native summary and button and an interactive Slack destination receives a text section and a scoped button linked to the same permitted intent

#### Scenario: Degraded destination
- **WHEN** valid content cannot be represented on a destination and text fallback is allowed and sufficient
- **THEN** the destination receives only approved accessible text and Studio records the reason without raw UI data, unintended mentions or active links

#### Scenario: Interaction required
- **WHEN** an essential action cannot be rendered or the alternative would omit required meaning
- **THEN** delivery is unsupported and group notification preflight rejects the batch before sending to any member

### Requirement: Incremental safety and completion
A streaming Reply SHALL apply only complete validated messages in order to one scoped UI instance. It SHALL validate references before making affected components visible and preserve a single final logical result. Final delivery SHALL fold valid updates before conversion.

#### Scenario: Update, replay and delete
- **WHEN** a Web stream creates a card, updates a bound value, repeats an acknowledged update and deletes the surface
- **THEN** the value changes once, the deleted region disappears, its actions expire and replay cannot resurrect it

#### Scenario: Bad update after output
- **WHEN** an invalid update, sequence gap or permission loss follows visible content
- **THEN** the renderer stops applying unverified updates, disables affected actions and reports interruption without duplicate delivery or silent downgrade

### Requirement: Trusted actions
Interactive callbacks SHALL authenticate the transport and actual actor, validate the pinned action schema, reauthorize tenant, agent, recipient or shared audience, conversation, UI revision and operation, and enforce expiry and replay protection. UI events SHALL never implicitly grant approval, route access or tool execution.

#### Scenario: Authorized action
- **WHEN** a permitted user invokes a current registered event from Web or Slack
- **THEN** the system invokes only its declared handler once under the actor's permissions and scopes any response to the permitted audience

#### Scenario: Reject replay and substitution
- **WHEN** a callback is forged, stale, duplicated, clicked by another private recipient or supplied with substituted context
- **THEN** it produces no new effect, reveals no private data and records a redacted outcome

### Requirement: SDK converter implementations
The SDK SHALL ship a React chat converter with shadcn/ui and Tailwind CSS and a Slack Block Kit converter behind SurfaceConverter.

#### Scenario: Render a shared card
- **WHEN** consumers choose the two converters for the same validated card
- **THEN** React uses accessible Card and Button components with static responsive utilities and stable keys
- **AND** Slack supplies bounded plain text sections, opaque action values and an accessible top-level summary

### Requirement: Paired content on every logical send
Reply, Notify and Notify Group SHALL carry validated A2UI and nonempty, independently readable plain text in one logical delivery. Both representations SHALL share authorization, audience, sequence, idempotency and history. Conversion SHALL preserve authoritative text and required controls.

#### Scenario: Stream Reply
- **WHEN** an authorized stream updates Acme from 12 seats to 14 and a client reconnects after the first update
- **THEN** each frame carries its matching text snapshot and A2UI operation, replay returns the same remaining pair, and completion contains all operations and final text once
- **AND** invalid text prevents the paired frame from being published

#### Scenario: Independent recipients and renderers
- **WHEN** literal or rich content reaches an authorized chat or notification destination
- **THEN** the consumer can read plain text without interpreting A2UI, and the renderer can use A2UI without extra generation
- **AND** each recipient has one send and one history entry, with no second text post or transfer of action grants between recipients

### Requirement: Interactive surface compatibility
The system SHALL render tool and approval events using declared surface capabilities and verify action context on submission.

#### Scenario: A user opens an expired approval on a text-only surface
- **WHEN** a user opens an expired approval on a text-only surface
- **THEN** safe text remains readable and no decision can be submitted
