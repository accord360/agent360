# studio-agent-playground Specification

## Purpose

Give operators a safe place to test a registered agent, diagnose individual replies and compare a proposed change before review.

## Requirements

### Requirement: Open an agent test with visible execution boundaries
Studio SHALL provide one chat-only Playground with persistent message input, private thread history and execution boundaries visible before sending. Agent configuration SHALL remain in the dedicated agent tabs.

#### Scenario: Start safely
- **WHEN** a tester opens Playground on desktop or mobile
- **THEN** the shell identifies the agent and Playground once, with no extra title row, isolated-test badge, version switch, scenario shortcuts, instructions, model controls or configuration drawer
- **AND** no message is sent until the tester submits one and any required confirmation succeeds

#### Scenario: Send or retry a message
- **WHEN** a tester sends a message or retries a failed turn, including from a historical comparison
- **THEN** Studio submits only the published version with no instruction or model override
- **AND** messages show author and time in a single chronological log with access to authorized reply evidence
- **AND** older draft and comparison replies remain readable without offering edits or applying their settings

#### Scenario: Unsupported or forbidden agent
- **WHEN** testing is unavailable or access is lost
- **THEN** Studio explains the restriction and sends no request to a live chat fallback

### Requirement: Restore private test conversations
The harness SHALL retain bounded test threads, ordered turns, effective version references and permitted reply evidence separately from live conversations. It SHALL scope access by principal, organization, project, application, environment and agent. Studio SHALL support new, resume and delete with an explicit retention limit.

#### Scenario: Leave and return
- **WHEN** a tester sends two turns, opens another agent and reloads the original thread link after a server restart within retention
- **THEN** the original ordered transcript and selected reply return without repeating work and the next turn continues only that thread's isolated context

#### Scenario: Switch account or lose access
- **WHEN** the connection or scope changes during a stream or authorization is revoked
- **THEN** Studio clears affected state, rejects late frames and the harness refuses further reads and execution including direct links and cursor reuse

#### Scenario: Clear test data
- **WHEN** an idle thread expires or its owner deletes it
- **THEN** its transcript, test memory, snapshots and event replay are unavailable even by saved links and no live history is removed

### Requirement: Validate and execute a private draft
The harness SHALL resolve a pinned published baseline and validate permitted draft instructions and approved model settings against it. Isolated execution SHALL use the resolved inputs with current policy, schema checks and bounded resources. Drafts SHALL never change grants, install executable code or implicitly write source, publish, review or deploy.

#### Scenario: Try an instruction edit
- **WHEN** an editor changes instructions and a supported model parameter and sends a Draft turn
- **THEN** the test model receives those resolved values, Studio identifies the exact tested draft and its differences, and both the running release and original saved draft remain unchanged
- **AND** the user can deliberately carry the changes to the existing authorized edit and review flow with base checks

#### Scenario: Stale or unsupported edit
- **WHEN** the baseline advances before execution, the requested snapshot is missing, or the request contains an undelegated field, invalid schema, unapproved model or source patch
- **THEN** the harness rejects the test before inference, keeps the user's permitted edits available for reconciliation and never silently substitutes published values

### Requirement: Isolate test effects and require separate live intent
Isolated turns SHALL use private test state, validated tool fixtures and inert actions. External inference SHALL require distinct permission and informed confirmation of provider, data scope and potential cost. Real actions SHALL be confined to separately confirmed authorized published execution and remain subject to ordinary approvals and limits.

#### Scenario: Encounter an effect
- **WHEN** a test requests a tool, notification, memory update, nested workflow, interactive action or other external effect
- **THEN** only an approved simulation or test-local operation occurs, labeled with its outcome, and missing safe support blocks that operation without invoking a real handler
- **AND** no live memory, application rows, files, delivery queues, Slack messages or production action tokens are read or changed by the simulation

#### Scenario: Authorize inference only
- **WHEN** a tester confirms a permitted external model for the displayed test inputs
- **THEN** only the approved inference request may leave the test boundary and tools remain mocked
- **AND** changing scope, model or inputs invalidates the confirmation

#### Scenario: Configured provider unavailable
- **WHEN** the harness lacks the test inference grant or an eligible model
- **THEN** the conversation explains the issue and cannot send, with no offline probe or live action fallback

#### Scenario: Enter live chat
- **WHEN** a tester opens an agent or follows a legacy Live chat link
- **THEN** Playground is the only conversation view in Studio and the legacy link resolves to the same isolated Playground
- **AND** missing test access is explained without sending a message, starting a live session or bypassing server permissions

### Requirement: Compare equivalent inputs
Compare SHALL run Published and Draft from the same frozen conversation prefix, request, initial test memory, tool fixtures and limits with independent state and separately identified results. Studio SHALL expose changed settings, inference variability, timing and any known usage or errors without promising deterministic model output.

#### Scenario: Diagnose a repeated GTM question
- **WHEN** a synthetic GTM thread contains an established seat count, a follow-up elicits a repeated question and an editor compares revised instructions
- **THEN** the tester can locate the earlier fact, see which context reached each model and inspect the two outcomes and mock qualification calls side by side
- **AND** an instruction-sensitive fixture verifies the change reached only Draft with zero publications, live memory access, real tool calls or Slack deliveries

#### Scenario: Partial failure
- **WHEN** one comparison branch times out or fails validation
- **THEN** its error is distinct from any available successful result, neither branch changes the other's state and comparison is marked incomplete

### Requirement: Follow execution and recover safely
The harness SHALL stream ordered, resumable progress per turn and genuine incremental response text when supported and safe to display. Studio SHALL distinguish waiting, active, interrupted, stopped, failed and completed work. Reconnection and duplicate sends SHALL never create another execution for the same request identity.

#### Scenario: Recover a stream
- **WHEN** a connection drops during an incremental response and the user returns
- **THEN** Studio resumes from the last acknowledged position or restores retained state, renders each event once and shows the final validated answer once without resending the turn

#### Scenario: Buffered or constrained response
- **WHEN** inference is buffered or output requires validation before disclosure
- **THEN** Studio streams available stage updates, identifies buffered text and withholds unvalidated content without manufacturing token progress

#### Scenario: Stop or retry
- **WHEN** the tester requests Stop during a pending model call
- **THEN** Studio distinguishes requested cancellation from confirmed termination, suppresses further test work after cancellation and exposes any irrecoverable interruption
- **AND** an intentional new attempt is linked to its predecessor while transport retries reuse the original identity

### Requirement: Inspect a specific reply
Each reply SHALL link to its own authorized run evidence and effective model and instructions. Studio SHALL separate recorded spans, workflow events, tool decisions, test memory changes, request context and diagnostics. Inspection SHALL redact sensitive values, credentials, private reasoning and unauthorized content.

#### Scenario: Inspect a degraded success
- **WHEN** the operator selects a reply that completed through a fallback
- **THEN** Studio shows status separately from the recorded reason, ordered timing, mock or blocked tool outcomes, permitted context and memory evidence, and navigation to that run and back to the selected reply

#### Scenario: Evidence unavailable
- **WHEN** spans expired, a field is restricted or a provider omitted usage
- **THEN** the inspector distinguishes missing, restricted and recorded data, retains permitted events and invents no spans, counts, facts or causes

### Requirement: Use the playground across devices
Studio SHALL provide the same chat actions on wide and narrow screens. It SHALL avoid horizontal page overflow and preserve the reader's position during updates.

#### Scenario: Work at narrow width
- **WHEN** a tester uses a phone or a keyboard
- **THEN** the thread list, conversation, composer and per-reply run links remain reachable without a settings drawer

#### Scenario: Receive updates while reading
- **WHEN** the tester scrolls up while a response arrives
- **THEN** the conversation stays in position until the tester chooses to return to the latest message

### Requirement: Live confirmations tolerate synchronous storage
The harness SHALL isolate synchronous catalog reads from asynchronous HTTP workers during proof issuance and verification.

#### Scenario: A PostgreSQL-backed confirmation is checked
- **WHEN** Studio requests a live confirmation and submits a mismatched request
- **THEN** the harness rejects execution and subsequent catalog reads succeed
