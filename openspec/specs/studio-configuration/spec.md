# studio-configuration Specification

## Purpose

Enable developers and business analysts to inspect and configure a running application through a separate web Studio client.

## Requirements

### Requirement: Durable component discovery
A PostgreSQL-backed server SHALL transactionally persist every registered component's identity, dependencies, schema, safe configuration and revision history before readiness. It SHALL seed developer defaults including prompt version one once per application and environment.

#### Scenario: Concurrent first starts
- **WHEN** two instances start against an empty catalog
- **THEN** each component has one initial version and each prompt matches its developer declaration

#### Scenario: Restart and redeploy
- **WHEN** code defaults change after an analyst publishes a revision
- **THEN** the server preserves that publication, records a reviewable candidate and rejects incompatible activation without discarding history

#### Scenario: Storage unavailable
- **WHEN** configured PostgreSQL storage is unavailable
- **THEN** readiness fails without silently switching to an empty catalog

### Requirement: Authenticated management API
The application server SHALL expose scoped discovery of the entire component graph, channel availability, prompts and editable fields at startup. It SHALL enforce separate read, edit, preview and publish privileges and exclude credentials and executable code from storage and responses.

#### Scenario: Discover with limited access
- **WHEN** an authorized reader requests an agent
- **THEN** the response includes permitted effective settings, bindings, dependencies, version and field constraints without secret values

#### Scenario: Attempt to bypass policy
- **WHEN** a chat user requests administration or an analyst tries to enable Slack for Web-only HR
- **THEN** the server rejects the operation without changing state

### Requirement: Versioned publication
The server SHALL allow authorized analysts to edit developer-delegated fields across component types, validate related changes as a unit, publish atomically with concurrency checks and retain an audit history. Runs SHALL use their pinned configuration subject to current authorization.

#### Scenario: Publish a prompt and a model limit
- **WHEN** a BA publishes a valid draft within the allowed ranges
- **THEN** new runs on all instances use both changes while prior runs resume with the original revision

#### Scenario: Conflicting editors
- **WHEN** another publication advances the generation before a draft is published
- **THEN** the stale write fails with HTTP 409 and no partial update

#### Scenario: Restore
- **WHEN** a publisher restores a previous configuration
- **THEN** validation and publication produce a new audited revision without erasing history

### Requirement: Independent web Studio
The React web app in apps/studio-web SHALL connect through the server API and provide catalog navigation, schema-based editing, isolated preview, diff, publish and restore without direct database access.

#### Scenario: Analyst edits a prompt
- **WHEN** an analyst edits GTM instructions and previews a fixture
- **THEN** Studio displays the difference from the active prompt without touching production memory, external services or live settings until publication

#### Scenario: Close Studio
- **WHEN** Studio disconnects during a workflow
- **THEN** the application continues processing independently

### Requirement: Local sync to developer source
Studio SHALL let an authorized local developer explicitly copy selected revision fields to declared source files after reviewing a diff. It SHALL preserve unrelated edits and keep source changes independent from publication and Git operations.

#### Scenario: Bring a BA prompt into Git
- **WHEN** the developer selects the published GTM prompt in an opted-in matching local workspace, reviews the diff and confirms
- **THEN** Studio updates the bound prompt file, leaves the change uncommitted and rebuilding loads the same text without creating another publication

#### Scenario: Protect local changes
- **WHEN** a target changes after preview or conflicts with the baseline
- **THEN** Studio stops before writing and shows the conflict for review

#### Scenario: Remote or invalid target
- **WHEN** the session is remote, lacks developer permission or requests a path outside approved bindings
- **THEN** sync is unavailable and no source file changes

### Requirement: Accord360 design system
Studio SHALL use React, TanStack Start, Bun, Tailwind CSS and the shared @accord360/ui theme and shadcn/ui components. Workspace writes SHALL be limited to an explicitly enabled local development server.

#### Scenario: A BA works from the browser
- **WHEN** a BA opens the hosted Studio URL and selects GTM
- **THEN** the prompt, channel state, history and permitted publication actions appear within the shared Accord360 shell and no workspace write route is deployed

#### Scenario: Resize the editor
- **WHEN** a user narrows the window or navigates by keyboard
- **THEN** editing, review and publication remain accessible with visible focus and environment labels and no overlapping controls

### Requirement: One scoped Studio across deployment modes
Studio SHALL use one web client for local, self-hosted and managed connections. It SHALL negotiate capabilities and enforce isolation across identities, organizations, projects, applications and environments in both client and server.

#### Scenario: Switch from local to managed
- **WHEN** a developer switches while local requests and streams are pending
- **THEN** new screens show only the authorized managed workspace, discard late local responses and disable source sync without uploading local drafts

#### Scenario: Operate offline
- **WHEN** a developer connects to an isolated local runtime with fixtures
- **THEN** discovery, test execution and inspection work without an Agent360 cloud account or outbound telemetry

### Requirement: Managed resource creation
When the server advertises authoring and deployment, Studio SHALL support authorized application, agent and workflow creation using registered components and shared versioned schemas.

#### Scenario: Start from an empty managed project
- **WHEN** an authorized user creates an application, configures an agent, composes a typed workflow, previews and publishes it and requests deployment
- **THEN** Studio shows the resulting deployment state and links the active revision to its runs without requiring a local checkout

#### Scenario: Protect production
- **WHEN** a user with edit rights alone directly requests deployment
- **THEN** the server denies the operation without changing the active release

### Requirement: Add an authorized agent surface
Studio SHALL allow a permitted editor to propose an unattached application-approved surface for the selected agent. Only publication SHALL enable new traffic. The server SHALL reject unauthorized, stale, duplicate and ineligible additions independently of the UI.

#### Scenario: Attach a previously unused destination
- **WHEN** a publisher approves a valid new attachment
- **THEN** new messages on that surface reach the agent across restarts and replies stay in the originating conversation

#### Scenario: No eligible destination
- **WHEN** the application authorizes no additional destinations or publication is unavailable
- **THEN** Studio explains why a surface cannot be added and the server prevents unauthorized changes

#### Scenario: Manage a connection from its agent
- **WHEN** two agents share the same channel
- **THEN** The server retains the shared surface without a standalone Studio page. The authorized operator adds, enables or disables each connection only on the owning agent’s Surfaces tab without affecting other agents

### Requirement: Inspect agents and workflows in context
Studio SHALL present authorized prompt revisions and editing under agent Instructions, and render workflow transitions from the registered graph. Steps SHALL be a searchable library within Workflows, with one entry per explicitly identified definition version and permitted usage links. Unidentified registrations SHALL remain separate.

#### Scenario: Navigate a composed workflow
- **WHEN** a developer opens a workflow with tool, agent, and nested workflow calls
- **THEN** Studio shows directed transitions and branch labels, links visible targets and provides step inspection without exposing executable code

#### Scenario: Publish instructions
- **WHEN** an operator opens a legacy agent prompt link
- **THEN** Studio opens the authorized agent Instructions tab with the same revision, review, publish and local sync permissions

### Requirement: Review and restore complete agent versions
Studio SHALL offer a safe Markdown editor and preview for system instructions, and show published agent history under Versions. The server SHALL reconstruct each distinct agent state from persisted generation snapshots, including display name, instructions, limits, model, memory, tool connections and surface attachments. Restore SHALL validate current grants, eligibility and generation and append one atomic revision scoped to that agent.

#### Scenario: Restore without rolling back unrelated changes
- **WHEN** an authorized publisher selects an earlier compatible agent state after another agent changed
- **THEN** the selected agent returns to that state in a new generation, the other agent stays unchanged and both earlier states remain available

#### Scenario: Reject invalid restore
- **WHEN** history is incomplete, access is restricted, a required capability has changed or the reviewed generation is stale
- **THEN** no partial restore is published

#### Scenario: Continue chat after incomplete intake
- **WHEN** an operator switches from a partial qualification to a general conversation
- **THEN** Studio identifies the configured model and the current request reaches that provider without authorizing invented lead data, tool calls or pricing

### Requirement: Configure model and structured contracts per agent
Studio SHALL offer an agent-scoped selector limited to developer-approved models on the configured provider. Optional local JSON Schemas SHALL constrain input before inference and output before delivery on supported agent invocations. Unconfigured schemas SHALL preserve text behavior. Publication and restore SHALL observe current permissions, allowlists, validation and generation pinning.

#### Scenario: Change one model
- **WHEN** an operator publishes a supported model for one agent
- **THEN** new invocations use that model, existing generations retain their selection and other agents remain unchanged

#### Scenario: Reject an invalid contract
- **WHEN** a schema requires external resolution, uses unsupported features or is malformed
- **THEN** the server refuses publication and explains the error without resolving external resources

#### Scenario: Validate a structured turn
- **WHEN** a message fails the input or output contract
- **THEN** invalid input fails before inference and invalid output is withheld from delivery

#### Scenario: Workflow-only agent
- **WHEN** a typed workflow invokes an internal agent with JSON input and no chat bindings
- **THEN** typed and published schema constraints apply, the next step receives structured JSON and Studio does not implicitly expose a chat endpoint

#### Scenario: Control exposure independently of workflow use
- **WHEN** an authorized editor marks an agent Internal
- **THEN** user messages and playground requests cannot reach it, saved surface connections remain intact and authorized workflows may continue invoking the same registered agent

#### Scenario: Prepare local trigger drafts
- **WHEN** an operator opens Triggers in Studio
- **THEN** only webhook and cron choices appear, with multiple browser-local workflow drafts and no activation, server writes, credentials or scheduling

#### Scenario: Inspect a vertical workflow
- **WHEN** an operator selects a node
- **THEN** the inspector shows authorized step and trigger metadata, separates shared configuration from local drafts and places visible webhook and cron entries before the start step

#### Scenario: Test a reusable step
- **WHEN** an operator with execute and component access tests a registered pure function
- **THEN** Studio runs only an explicitly opted-in deterministic handler without a workflow host and compares its actual result with an optional expected value

### Requirement: Step schema configuration
Studio SHALL support optional input and output JSON Schemas scoped to each step definition and version with authorized publication and restoration. These constraints SHALL preserve registered contracts and apply during workflow execution and isolated tests.

#### Scenario: Publish a shared step schema
- **WHEN** an editor authorized for all registrations publishes compatible schemas from Steps or a workflow inspector
- **THEN** every use of that definition version enforces them on new runs and tests while unrelated steps retain their own contracts

### Requirement: Review local configuration against source
Opted-in developers SHALL be able to compare editable GTM settings with allowlisted source configuration loaded on rebuild. Studio SHALL identify unsupported fields, require review, and reject concurrent changes without committing or deploying.

#### Scenario: Source changes during review
- **WHEN** a developer applies a reviewed change after the source or active revision changes
- **THEN** Studio refuses the stale write and requires a fresh comparison

#### Scenario: Edit registered component logic locally
- **WHEN** a developer opts into source access for a matching local project and reviews an edit to a registered source file
- **THEN** Studio updates only that authorized file after checking its original content and project identity, and leaves execution, rebuild and commit to the developer

### Requirement: Authorized component tests
Studio SHALL offer tests on agent, workflow, step, model and tool details with validated inputs, actual outputs and optional comparisons. Unavailable or unsafe actions SHALL be clearly identified.

#### Scenario: Run an isolated component
- **WHEN** an authorized operator tests an explicitly safe component
- **THEN** Studio returns the actual result or error without dispatching other application effects

#### Scenario: Use the model selected for an agent
- **WHEN** a developer configures or tests a model
- **THEN** Studio provides those actions in the agent detail and redirects legacy Models links to Agents

### Requirement: Triggered Workflows collection
Studio SHALL list each authorized registered route in a searchable Triggered Workflows collection within Workflows, including internal user-message routes, without changing dispatch or presenting browser drafts as registrations.

#### Scenario: Multiple triggers for one workflow
- **WHEN** an agent message route and a webhook route target the same workflow
- **THEN** each has a distinct entry identifying its trigger and workflow, and both links open the same existing workflow definition

### Requirement: Inspect iteration and registered triggers
Studio SHALL visualize For Each item and collection edges, source, concurrency and failure handling. Triggers SHALL list registered triggers separately from Triggered Workflows.

#### Scenario: Edit registered trigger settings
- **WHEN** a user saves a webhook path or cron schedule draft
- **THEN** Studio validates syntax and conflicting paths, persists a local inactive draft separately from registered settings, and leaves message triggers read-only and route bindings unchanged

#### Scenario: Plan authentication and recurrence
- **WHEN** a user configures a registered webhook or scheduled trigger
- **THEN** Studio stores only credential references, distinguishes timezone-aware clock recurrences from intervals and delays, and explains runtime limitations without changing active authentication or scheduling

#### Scenario: Switch between definition and binding
- **WHEN** a user opens a workflow definition
- **THEN** its graph shows start through end without trigger nodes, and opening a registered binding shows only its selected trigger connected to that same graph

#### Scenario: Create new components from collections
- **WHEN** an editor chooses Create new in any of the six component collections
- **THEN** Studio lets them save, inspect and revise an inactive draft scoped to this viewer and application, with valid references for bindings and no implicit registration or execution

#### Scenario: Inspect and review component settings
- **WHEN** a user searches, filters or sorts any component collection and opens a result
- **THEN** Studio defaults to Settings, presents the current values, offers editors review and save at the bottom for supported changes, separates inactive proposals from runtime settings, and preserves explicit Graph links

#### Scenario: Author a typed schema visually
- **WHEN** an editor opens input or output settings on an agent, step, workflow or tool
- **THEN** they can configure field types, nested objects, array items, required fields and supported constraints without typing JSON. JSON remains available. Invalid constraints block review, and local proposals do not replace code-owned runtime contracts.

### Requirement: Select a schedule time zone
Studio SHALL provide a keyboard-accessible Time zone dropdown for daily, weekly and monthly schedules and intervals with a specific first run. It SHALL list UTC first, default new plans to UTC, offer browser-supported IANA time zones and preserve previously saved selections.

#### Scenario: Start a schedule
- **WHEN** an editor opens a new daily plan on a device configured for a non-UTC zone
- **THEN** UTC is selected and supported alternatives are available without typing a zone name

#### Scenario: Save an alternate zone
- **WHEN** the editor selects America/New_York, reviews and saves the local draft, reloads Studio and reopens it
- **THEN** the summary and selection retain America/New_York and the registered UTC trigger is unchanged

#### Scenario: Reopen a legacy selection
- **WHEN** the saved identifier is absent from the browser's enumerated choices
- **THEN** Studio displays the saved identifier without silently replacing it and requires a valid choice before saving if it fails validation

#### Scenario: Use a schedule without a zone
- **WHEN** an editor chooses advanced UTC cron, a delay or an interval without a specified start time
- **THEN** Studio hides the dropdown and preserves existing scheduling semantics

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

### Requirement: Browse registered project components
Studio SHALL expose the authorized project inventory under Project → Advanced. It SHALL include Agents, Workflows, Steps, Tools, Surfaces and all other authorized mapped kinds under src/agent360_src, with searchable names and relative locations. The inventory SHALL preserve existing editor permissions and exclude source contents.

#### Scenario: Explore the connected project
- **WHEN** an operator opens the advanced inventory or follows a saved Components link with a valid project map
- **THEN** the groups reflect registered keys and offer links to editors, including agent-owned surface settings

#### Scenario: Respect visibility and availability
- **WHEN** a mapping is missing, invalid, foreign or outside the permitted catalog
- **THEN** Studio discloses no unapproved entries or paths and the ordinary libraries remain usable

#### Scenario: Return to a filtered project
- **WHEN** a user searches, chooses a group, visits a component and navigates back
- **THEN** the browser restores the filter and search from the URL

#### Scenario: Inspect source deliberately
- **WHEN** an authorized developer opens a technical definition, source selection, edit or review
- **THEN** Studio presents the applicable project, repository, branch, revision, deployment, mappings, dependencies, permitted changes and review controls with existing authorization and conflict checks
- **AND** technical counts remain scoped to authorized definitions and missing source access never removes ordinary task navigation

### Requirement: Agent tool assignments
The system SHALL let authorized editors discover eligible tools, inspect assignments and publish per-agent changes with generation checks.

#### Scenario: One agent disables a shared tool and publishes while a second agent retains it
- **WHEN** one agent disables a shared tool and publishes while a second agent retains it
- **THEN** new runs honor each assignment independently and stale drafts conflict

#### Scenario: Agent tool assignments succeeds
- **WHEN** an authorized editor enables a registered tool in a valid draft
- **THEN** only publication makes it available to new runs and existing runs retain their pinned revision

### Requirement: Navigate Studio by task
Studio SHALL make Agents, Workflows, Tools and Runs & traces directly accessible alongside Dashboard. It SHALL keep project and environment visible, group technical discovery under Project → Advanced and present settings at the relevant agent, tool or workflow. It SHALL preserve authorized deep links and scoped selection across refresh, Back and Forward.

#### Scenario: Find the GTM agent without technical clutter
- **WHEN** the authorized project includes one continuation, two memory policies, model definitions and mapped source files
- **THEN** the default sidebar, Dashboard, primary collections and initial Playground show no generic Components destination, inventory chip list, “Continuation 1”, “Memory policies 2”, “Model definitions”, raw registration keys, file paths or Git metadata panels
- **AND** the tester can open the agent's Playground directly from Agents and find its instructions, model, memory and tool assignments in context

#### Scenario: Navigate workflow variants
- **WHEN** a user opens Workflows
- **THEN** definitions remain prominent with searchable Steps, Triggers and Triggered Workflows available within that area, distinct from one another and from local drafts
- **AND** the user can find each existing route and graph without a new speculative Stream Workflows category or any change to dispatch

#### Scenario: Follow existing links
- **WHEN** a user opens an existing Components, Steps, Triggers, Triggered Workflows, agent, instruction, workflow graph, tool or run link
- **THEN** the authorized destination, search, filters, selection and relevant tab are restored in context, and Back and Forward restore the prior view
- **AND** restricted selections disclose no hidden content and Runs & traces retains its dedicated diagnostic layout without a playground panel
