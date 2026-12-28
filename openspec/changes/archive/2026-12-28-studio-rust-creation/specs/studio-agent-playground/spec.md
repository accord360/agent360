## MODIFIED Requirements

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

### Requirement: Use the playground across devices
Studio SHALL provide the same chat actions on wide and narrow screens. It SHALL avoid horizontal page overflow and preserve the reader's position during updates.

#### Scenario: Work at narrow width
- **WHEN** a tester uses a phone or a keyboard
- **THEN** the thread list, conversation, composer and per-reply run links remain reachable without a settings drawer

#### Scenario: Receive updates while reading
- **WHEN** the tester scrolls up while a response arrives
- **THEN** the conversation stays in position until the tester chooses to return to the latest message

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
