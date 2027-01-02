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
Studio SHALL visualize For Each item and collection edges, source, concurrency and failure handling. Triggers SHALL list registered triggers separately from Triggered Workflows. Studio SHALL distinguish forward, return and exit paths and retain visible branch conditions in the graph and its inspector.

#### Scenario: Follow a loop in a triggered workflow
- **WHEN** a user opens a graph with an entry, a loop decision, a step returning to that decision and an exit
- **THEN** the user can trace the entry through the decision to the exit and see the loop step beside the decision with separate outgoing and returning arrows
- **AND** the inspector identifies the same paths without listing hidden steps or displaying an empty workspace notice

#### Scenario: Follow labeled branches
- **WHEN** a user opens a branching definition or its registered trigger
- **THEN** the graph reserves space for branch labels and follows the layout engine's routed edges around the step cards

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
- **WHEN** an editor chooses New local draft in any of the six component collections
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
Studio SHALL expose the authorized project inventory only on demand under Project Settings → Diagnostic catalog. It SHALL include Agents, Workflows, Steps, Tools, Surfaces and all other authorized mapped kinds under src/agent360_src, with searchable names and relative locations. The inventory SHALL preserve existing editor permissions and exclude source contents.

#### Scenario: Explore the connected project
- **WHEN** an operator opens the diagnostic catalog or follows a saved Components link with a valid project map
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
Studio SHALL show Dashboard, Agents, Triggered Workflows, Runs & traces and MCP Servers. Tools SHALL appear under Agents only. Studio SHALL show project and environment, put technical diagnostics under Project Settings → Diagnostic catalog, and keep settings and reuse actions with each agent, tool or workflow. Authorized deep links and selections SHALL survive refresh, Back and Forward.

#### Scenario: Find the GTM agent without technical clutter
- **WHEN** the authorized project includes one continuation, two memory policies, model definitions and mapped source files
- **THEN** the default sidebar, Dashboard, primary collections and initial Playground show no generic Components destination, inventory chip list, “Continuation 1”, “Memory policies 2”, “Model definitions”, raw registration keys, file paths or Git metadata panels
- **AND** the tester can open the agent's Playground directly from Agents and find its instructions, model, memory and tool assignments on the agent detail tabs outside the conversation

#### Scenario: Navigate workflow variants
- **WHEN** a user selects Triggered Workflows in the sidebar
- **THEN** Studio opens the registered bindings at `/triggered-workflows`, with Triggered Workflows first and selected, followed by Definitions, Steps and Triggers
- **AND** selecting Definitions opens `/workflows` and keeps the same sidebar entry active
- **AND** the user can find each existing route and graph without a new speculative Stream Workflows category or any change to dispatch

#### Scenario: Follow existing links
- **WHEN** a user opens an existing Components, Steps, Triggers, Triggered Workflows, agent, instruction, workflow graph, tool or run link
- **THEN** the authorized destination, search, filters, selection and relevant tab are restored in context, and Back and Forward restore the prior view
- **AND** restricted selections disclose no hidden content and Runs & traces retains its dedicated diagnostic layout without a playground panel

#### Scenario: Browse shared tools from Agents
- **WHEN** a user selects Agents in the sidebar
- **THEN** the collection tabs are labeled Agents and Tools in that order, with Agents selected by default
- **AND** Tools opens the searchable library with Agents active in the sidebar and preserves existing tool URLs
- **AND** the Tools tab on an individual agent continues to manage only that agent's assignments

#### Scenario: Configure an agent or a workflow
- **WHEN** a user selects an agent, workflow definition or triggered workflow
- **THEN** the details default to Settings, followed by task-specific configuration and then the applicable testing, history, usage and source views in a consistent order
- **AND** agent settings lead to the authorized instructions, tools and surfaces, and the triggered workflow Access tab opens its own access check

#### Scenario: Use consistent collection controls
- **WHEN** a user opens a collection in Agents or Triggered Workflows
- **THEN** the same tab row sits above the heading and authorized actions, followed by search, filters, sorting and the view switch
- **AND** there is at most one primary creation action, with browser drafts clearly distinguished from source creation
- **AND** runtime schedules remain accessible on both Triggered Workflows and Definitions without occupying a separate toolbar row

### Requirement: Discover reusable definitions by task
Studio SHALL support discovery and reuse directly in Agents, Workflows, Tools and MCP Servers without an Advanced or Registry page. It SHALL show understandable labels, purpose, contracts, effects, authorized where-used relationships and appropriate actions. Routine views SHALL exclude generic inventory counts, source paths, internal keys and Git panels.

#### Scenario: Find a qualification workflow
- **WHEN** an editor searches for qualification from Tools, the GTM tool picker or the Lead Intake workflow step picker
- **THEN** the single selected qualification tool provides a summary, input and result, dependencies and links to its GTM tool and lead intake placements
- **AND** the editor can inspect each placement separately and navigate to permitted executions without confusing them with definitions or mistaking the former qualification workflow for another active implementation

#### Scenario: Prevent a renamed inventory
- **WHEN** a project has many mapped settings, models, continuations, surfaces and policies
- **THEN** no Advanced, Registry or generic inventory destination appears and everyday views exclude technical category counts, file paths and raw IDs
- **AND** authorized technical discovery, Git connection, source review, deployment and rollback remain reachable from Project Settings

#### Scenario: Respect limited access
- **WHEN** a viewer can inspect a definition but cannot bind it, inspect an account or see a consumer
- **THEN** no hidden names or totals are exposed and direct requests enforce the same restrictions

### Requirement: Compose at the point of use
Agents SHALL own contextual tools, instructions, model, memory, skills and MCP assignments. Workflows SHALL own steps, nested uses, skills, MCP and triggers. Studio SHALL preview each use's mapping, description, permissions and locked contract separately from changes to a shared definition.

#### Scenario: Reuse without copying
- **WHEN** an author binds a workflow as an agent tool and the same workflow as an intake step
- **THEN** the editor validates both mappings and shows the intended placement and affected consumers before review
- **AND** revising one placement does not rewrite the other or deploy the change

#### Scenario: Choose a structured result
- **WHEN** an editor places an agent twice with different input forms and output schemas
- **THEN** each placement previews its own result contract and explains an incompatible model or mapping before submission

#### Scenario: Preserve safe test and review
- **WHEN** an editor opens Playground after preparing a change
- **THEN** the supported isolated drafts and comparisons retain their boundaries and unsupported composition changes are marked untested
- **AND** no simulation executes real tools, emits Slack messages or implies publication and live use still requires separate explicit consent

### Requirement: Explain and configure execution access
Each triggered workflow SHALL display the run mode, subject policy and distinct Connected App and MCP server requirements. It SHALL explain scopes, reasons, placement paths, effective selections, missing or revoked access and permitted resolution. Studio SHALL distinguish configuration readiness from the user's actual grant state.

#### Scenario: Explain why access is needed
- **WHEN** a workflow calls an agent whose skill uses a server with Drive and a tool needing Calendar and Sheets
- **THEN** the editor can trace all four requirements to the trigger, see allowed paths and identify exactly which grant blocks readiness
- **AND** server login alone cannot mark the affected app paths ready

#### Scenario: Inspect a system override
- **WHEN** the root uses Calendar A and a nested agent overrides it with system connection B
- **THEN** its step shows inherited B, a grandchild choosing root shows A and the unaffected sibling remains A
- **AND** a separate MCP server selection leaves app choices intact and revoking B identifies affected paths with no silent fallback

#### Scenario: Prevent cross-mode choices
- **WHEN** an operator switches between user and system policies for two triggers on the same workflow
- **THEN** User mode describes the initiating user's personal connection flow and any approved shared operations, without offering a personal account switch or credential fallback
- **AND** system mode lists only eligible system connections for that designated identity and rejects unauthorized or incomplete changes even by direct request

#### Scenario: Review a shared operation
- **WHEN** a developer authorized to assign shared access selects a specific company knowledge lookup on a User route
- **THEN** Studio shows the approved connection, path, operation, resources, remaining user restrictions and unchanged personal Calendar requirement before review
- **AND** unauthorized editors cannot assign it even by direct API, and the run view exposes safe provenance without credential material

#### Scenario: Distinguish setup and authorization
- **WHEN** a custom app has a user configuration and a server has an unprovisioned system configuration
- **THEN** Studio distinguishes registrations and setup from valid connections and never infers readiness from an authentication method
- **AND** missing personal access points to private Connect, while revoked shared access identifies affected paths for authorized repair without showing other users' accounts

#### Scenario: Resolve an interrupted run
- **WHEN** a verified user must connect from Slack to finish a request
- **THEN** an authorized operator sees a sanitized waiting reason and the originating user completes authorization through the private origin
- **AND** the same run reflects continuation with no replay action, secret or transferable Connect link in Studio

### Requirement: Verify everyday usability
Studio SHALL support keyboard, screen reader and responsive use in both themes, retain context across navigation and distinguish loading, empty, denied, stale and retryable states without exposing restricted data.

#### Scenario: Measure end-to-end task completion
- **WHEN** a tester follows the same synthetic discovery, reuse, where-used and connection diagnosis tasks in Studio and a pinned reference fixture
- **THEN** the walkthrough records outcomes, assistance, errors and evidence per task and flags unsupported comparisons
- **AND** each Agent360 task can be completed independently without unauthorized actions or technical inventory on everyday screens

#### Scenario: Work on a narrow screen
- **WHEN** a keyboard user opens a binding inspector, encounters a missing permission and closes it
- **THEN** focus enters and returns predictably, reasons are readable without color alone and the primary action remains reachable without horizontal page scrolling

#### Scenario: Recover safely
- **WHEN** a repository revision changes during editing or a session loses access
- **THEN** the editor prevents stale submission, offers permitted recovery and clears disallowed detail and cached responses

### Requirement: Browse reusable trigger definitions
Studio SHALL present reusable event presets in channel wiring and route settings under Workflows.

#### Scenario: Reuse a message preset
- **WHEN** a developer selects Slack Message once and binds it to two agent workflows
- **THEN** channel wiring shows one preset with two authorized usage links, while the route settings remain separate
- **AND** selecting the preset alone neither activates ingress nor authorizes a call

### Requirement: Explain workspace access at the consumer
Studio and CLI SHALL present the authorized workspace, Sandbox, mount modes, effective tools, visibility to commands and capability restrictions for an agent or workflow step. Source inspection SHALL distinguish selected, requested, granted and deployed state without disclosing hidden resources.

#### Scenario: Compare tools with command visibility
- **WHEN** an editor inspects a consumer with three mounts and only a staged input for execution
- **THEN** the editor can tell which virtual paths are visible to tools, which files reach commands and which changes require review
- **AND** LocalSandbox displays a host-permission warning, unsupported capabilities have actionable reasons and an inaccessible sibling remains hidden

#### Scenario: Review the owner
- **WHEN** a publisher proposes a change to a shared mount, tool policy or execution provider
- **THEN** the review names authorized affected uses, opens the owning file and compares reviewed and running revisions
- **AND** missing permissions prevent review or application, a protected field stays read-only, and a draft never changes a running job or a deployed binding

#### Scenario: Navigate with limited space
- **WHEN** an operator opens the workspace details from an agent or workflow step using a keyboard or narrow viewport
- **THEN** loading, unavailable, empty and denied states are distinguishable, focus returns to the opening control on close and no global inventory is required

### Requirement: Protect tests and diagnostics
Studio tests SHALL use private fixtures by default and require separate operation-specific authorization for real execution. Diagnostic evidence SHALL correlate the consumer and operation with the pinned workspace and result while excluding sensitive content.

#### Scenario: Inspect a denied or timed-out command
- **WHEN** an operator follows a test reply to its run
- **THEN** authorized evidence identifies the affected step, adapter class, duration, byte counts and terminal reason without raw command arguments, host paths, credentials, files, streams, screenshots or keystrokes
- **AND** ordinary counters use bounded dimensions and no user, path, run or command labels

#### Scenario: Refuse stale consent
- **WHEN** Playground compares two drafts or a confirmed command changes scope, inputs, mount revision or adapter
- **THEN** each comparison uses an isolated fixture and stale confirmation cannot open the host, use a live desktop, publish artifacts or write into a checkout

### Requirement: Navigate the same association from its owners
Studio SHALL expose each authorized trigger and workflow association through Where used on either endpoint and direct edits to the single defining pair. It SHALL link other choices to the consumer that owns them, preserve contextual navigation and hide inaccessible details.

#### Scenario: Review a schedule from either side
- **WHEN** an editor opens daily-capacity and then capacity-plan
- **THEN** both paths expose one relationship, the same effective route and account policy subject to access, and one review destination
- **AND** the schedule opens its trigger source, workflow logic opens the workflow source and the destination opens only the inline pair

#### Scenario: Follow a channel choice
- **WHEN** an editor inspects GTM or HR and follows an assigned channel
- **THEN** the assignment belongs to the agent and transport configuration to the channel, with no independent project-level override
- **AND** users without review access cannot infer hidden selections or paths through links, counts, stale routes or previews

### Requirement: Use the same concepts in Studio and the SDK
Studio SHALL display the author-facing concepts from the SDK guide consistently in contextual editors, pickers, usage links, diagnostics and source review. Labels SHALL distinguish reusable definitions, configured placements, runtime instances and unavailable historical versions without changing stable references.

#### Scenario: Inspect derived memory tools
- **WHEN** an authorized editor checks project inspection and an agent's effective tools
- **THEN** both views identify memory-derived Recall or Store, the originating AgentMemory, allowed operations and access restrictions without prompting manual registration or exposing facts

#### Scenario: Identify shared tools and sandboxes
- **WHEN** an editor inspects an agent tool, the same tool in a workflow and the isolated renderer
- **THEN** Studio labels the shared item Tool in both contexts and presents Sandbox with its limits and network setting in one place
- **AND** the MCP Servers collection opens an individual MCP Server using the same terminology in selection, review and details

#### Scenario: Inspect an agent and its workflow
- **WHEN** a developer opens GTM, HR and their workflow editors
- **THEN** each agent shows its authorized model profile, instructions, channels, history and optional long-term access and the workflow shows Call Agent separately from Reply, including target, review and effect
- **AND** primary navigation stays task-oriented with no new resource inventory, source paths, internal IDs or technical category counts

#### Scenario: Review a shared change
- **WHEN** a permitted editor changes channel policy, table schema, storage settings or a step placement
- **THEN** preview distinguishes the owner and affected uses, shows the actual Git paths only on demand and preserves review, conflict and activation rules
- **AND** read-only fixtures, generated metadata, obsolete mappings, SDK bodies and unapproved resources offer no write, live test or hidden consumer disclosure

#### Scenario: Follow a historical qualification link
- **WHEN** an authorized user follows a saved qualification workflow link or opens a pinned run after the tool becomes the shared definition
- **THEN** historical evidence retains its original version, paths and recorded calls and links to a known replacement are labelled explicitly
- **AND** unavailable historical source is explained without fabricating an execution, installing a retired workflow or enabling its invocation

### Requirement: Compatible agent profile choices
Studio SHALL show only server-approved compatible profiles for the selected agent and configured provider in configuration and Playground. It SHALL distinguish names sharing a model ID, show effective settings and evidence scope, and explain authorized exclusions without exposing restricted entries.

#### Scenario: Empty selection
- **WHEN** the current profile is incompatible and no eligible option remains
- **THEN** Studio displays the unmet need and corrective action, disables affected tests and submission and makes no automatic substitution

#### Scenario: Bypassed selector
- **WHEN** a direct edit, test, compare, review, publication or run requests a stale, unauthorized or incompatible binding
- **THEN** server validation prevents the operation before mutation or inference and returns a safe actionable reason

### Requirement: Reviewed and pinned profile resolution
Profile definitions and references SHALL retain source provenance and existing review controls. Published versions and run pins SHALL preserve the resolved nonsecret profile identity, revision and settings.

#### Scenario: Shared definition changes
- **WHEN** a shared profile is edited
- **THEN** review shows the affected agents and effective changes, drafts leave live behavior intact and only new runs on the new published version adopt the change

#### Scenario: Resume after publication
- **WHEN** an older run resumes or retries after its profile name is reused
- **THEN** it uses its pinned configuration subject to current authorization or stops explicitly if unavailable

#### Scenario: Ambiguous legacy value
- **WHEN** two approved profiles match a historical raw model selection equally
- **THEN** historical versions retain their settings and migration to a named selection requires an explicit reviewed choice

### Requirement: Component run history
Studio SHALL present a Runs tab for agents, workflow definitions and triggered workflows. The harness SHALL filter authorized runs before returning the requested page in newest-first order.

#### Scenario: Inspect a specific binding
- **WHEN** two triggers share a workflow and a viewer opens Runs for one binding
- **THEN** only root runs dispatched by that binding appear, excluding direct calls and other bindings
- **AND** the viewer can filter by status, time or run ID, change pages and open a run trace

#### Scenario: Inspect agent or workflow history
- **WHEN** a viewer opens Runs for an agent or workflow definition
- **THEN** the log matches the addressed or invoked agent by registration key or the exact workflow and changing a filter returns to the first page
- **AND** a viewer without trace access receives no run records

### Requirement: Automated component tests and separate eval creation
Studio SHALL offer a Tests tab for agents, workflow definitions and triggered workflows without a separate singular Test tab. It SHALL let users create named eval rules separately and associate them with saved input cases.

#### Scenario: Run saved cases
- **WHEN** an authorized tester starts a case or suite on an eligible target
- **THEN** Studio executes the published agent or workflow and automatically checks each output against its assigned eval
- **AND** Studio distinguishes passes, failed assertions and execution errors without posting chat messages or dispatching a real trigger

#### Scenario: Protect test execution
- **WHEN** a target is unapproved, access is missing, or the tester declines a required live confirmation
- **THEN** Studio prevents execution and explains the outcome
- **AND** opening a tab or a legacy test bookmark never invokes a provider

#### Scenario: Reuse an eval
- **WHEN** a viewer saves a named eval separately from component tests
- **THEN** the viewer can select it on multiple cases in the same project without exposing saved inputs or rules to a different project or viewer

### Requirement: Inspect the actual execution
Studio SHALL provide the same execution inspection for component Runs and Tests using recorded evidence.

#### Scenario: Follow a workflow
- **WHEN** a user opens a run or test with a recorded plan
- **THEN** the entire graph shows the path taken, unselected branches and unvisited steps, and selecting any step shows its visits, attempts, timing, status and recorded decisions
- **AND** repeated decisions remain visible even when different visits select different targets

#### Scenario: Inspect an agent loop
- **WHEN** a user opens an agent run or test with loop evidence
- **THEN** each iteration identifies the model, tool actions, timing and outcome, including continuation, retry, replay, completion or failure
- **AND** historical gaps are identified explicitly and no private prompts, reasoning or tool data are projected

### Requirement: SDK workflow boundaries
Studio SHALL render distinct SDK `START` and `END` steps for workflow definitions, triggered workflows, tests and recorded executions and exclude both from executable step counts.

#### Scenario: Display a workflow with multiple exits
- **WHEN** a viewer opens a registered workflow with multiple terminal branches
- **THEN** the optional selected trigger precedes `START`, `START` leads to the entry step and the visible outer exits lead to one `END`
- **AND** neither a parallel branch completion nor a step named start or end replaces a workflow boundary

#### Scenario: Inspect run timing
- **WHEN** a run is queued, executing, waiting for approval, resumed or stopped
- **THEN** Studio distinguishes queue time from actual start, preserves the original start on resume, shows terminal time and outcome when recorded, and highlights only a successful return path to `END`
- **AND** an older checkpoint without timestamps never displays a fabricated time

### Requirement: Explain agent settings by stage
Studio SHALL identify build source, selected candidate and running settings in the current environment, explain their roles and mark visible additions, changes and removals against running values. It SHALL distinguish checkout and draft edits from build and running state.

#### Scenario: A candidate changes a limit
- **WHEN** the build source and running configuration specify four calls and a candidate specifies eight
- **THEN** the comparison identifies the candidate increase and explains that importing or drafting it leaves four configured for the running agent
- **AND** available revision identifiers distinguish the stages without implying an environment restriction

#### Scenario: A comparison is incomplete
- **WHEN** a candidate is unselected, unavailable or explicitly removes the agent
- **THEN** Studio distinguishes those states and only reports removal from authoritative evidence
- **AND** missing or restricted comparisons leave permitted running details usable without inferring differences or disclosing protected fields

### Requirement: Explain effective model call limits
Studio SHALL distinguish the configured call maximum from a reported effective limit and identify a binding environment ceiling alongside the setting.

#### Scenario: GTM Bot is capped
- **WHEN** GTM Bot has eight calls configured for the running build and the environment limits it to four
- **THEN** Studio shows eight configured, four effective and explains why the environment limits execution to four even if the configured value is saved again

#### Scenario: No override evidence
- **WHEN** only a configured value is available
- **THEN** Studio labels it as configured and makes no claim about an unreported ceiling or a historical run's limit

### Requirement: Flat agent destinations

Studio SHALL present a single ordered row of eligible agent destinations across details and Playground, without grouping or a standalone Source destination. It SHALL clearly distinguish the current destination from keyboard focus.

#### Scenario: Navigate an agent with all destinations
- **WHEN** an agent has instructions and Playground access and the row fits
- **THEN** show Settings, Instructions, Tools, Surfaces, Playground, Runs, Tests, Versions and Where used in order
- **AND** expose one current destination programmatically and by a non-color cue in both themes

#### Scenario: Constrained width
- **WHEN** the agent view cannot fit the row including at narrow widths or zoom
- **THEN** expose only a labeled keyboard-operable selector with the same eligible destinations and current value
- **AND** navigation requires no horizontal scrolling or duplicate focus stops

#### Scenario: Limited destinations
- **WHEN** a prompt is absent or Playground is unavailable
- **THEN** omit the corresponding normal entry and preserve the existing explanation and way back on a direct restricted Playground visit

#### Scenario: Move through Playground
- **WHEN** a tester follows a direct Playground link from Agents, opens Tests and navigates back
- **THEN** the same agent navigation is reachable throughout, Playground is selected on return and the chat retains a single agent and Playground heading with no configuration controls
- **AND** refresh and browser history resolve existing authorized links on desktop and mobile

#### Scenario: Inspect Settings
- **WHEN** an operator opens Settings
- **THEN** Instructions, Tools and Surfaces each have one primary destination without a second row of equivalent links, and useful summaries remain available

### Requirement: Explain access for each agent action
Studio SHALL explain each visible unavailable action in context, distinguish missing grants from operational prerequisites and offer permitted next steps without revealing protected resources.

#### Scenario: Mixed grants
- **WHEN** an editor can preview changes but cannot publish or restore
- **THEN** Studio keeps preview available, names the missing permission beside each affected action and provides an authorized access path or guidance to ask an administrator for that permission

#### Scenario: Source owns the change
- **WHEN** a setting requires source review
- **THEN** Studio explains the review requirement and links to the permitted review destination when available, otherwise offering safe maintainer guidance
- **AND** a stale revision or unavailable test binding gets its own recovery guidance instead of a permission request

### Requirement: Describe assigned tools
Studio SHALL present each agent tool's identity, enabled state and available authorized purpose together without requiring an edit.

#### Scenario: Incomplete descriptions
- **WHEN** one tool has a registered description and another lacks a visible description
- **THEN** the first shows its description and the second shows a neutral unavailable label without guessing from the name or affecting assignment controls

### Requirement: Summarize and filter agent runs
Studio SHALL show concise agent run summaries using available status, source, time, duration and execution context, include permitted failure details and support filtering by recorded source before pagination.

#### Scenario: Filter across pages
- **WHEN** a viewer selects a source while on a later page with status, time and ID filters
- **THEN** the first page contains the newest authorized matches across the agent's full history with all filters applied
- **AND** clearing source preserves other filters and includes otherwise matching runs with unknown source

#### Scenario: Diagnose a failure
- **WHEN** a failed run has a permitted failed step or reason
- **THEN** the row identifies the failure and available context with a permitted path to inspection
- **AND** absent diagnostics leave the status visible with a neutral fallback and no invented reason or raw payload

### Requirement: Show agent test evidence and potential charges
Studio SHALL surface current case and suite outcomes, distinguish requested and confirmed tested versions and warn about possible provider charges and tool effects before live execution.

#### Scenario: Decide whether to run
- **WHEN** a tester prepares a case or suite
- **THEN** Studio identifies the published target, case count and potential cost before confirmation, omitting numerical estimates unless supported by reliable pricing and usage inputs
- **AND** declining confirmation executes nothing

#### Scenario: Review a partial suite
- **WHEN** a suite stops after passes, assertion failures and execution errors
- **THEN** Studio distinguishes each outcome and unrun cases in the summary and exposes case details
- **AND** each result identifies the confirmed tested version when recorded or labels the requested generation and states that execution version is unconfirmed
- **AND** a later publication never relabels previous results as tests of the new version

### Requirement: Compare agent versions before restore
Studio SHALL allow authorized readers to compare two visible versions independently of restore, identify recorded authors and publication times where available and summarize restore impact before confirmation.

#### Scenario: Compare as a reader
- **WHEN** a reader without publish rights selects two versions
- **THEN** Studio identifies both revisions and shows added, changed and removed visible values with direction, flags incomplete coverage and leaves unavailable attribution unknown
- **AND** comparison performs no write or restore

#### Scenario: Attribute a local publication
- **WHEN** a full-catalog reader views a version with one matching publication record
- **THEN** Studio shows its publication time and identifies the reader as publisher only for a verified match
- **AND** restricted history, draft activity and unrelated generations disclose no audit metadata

#### Scenario: Review the target environment
- **WHEN** an authorized publisher reviews an earlier complete version
- **THEN** Studio compares it against the current agent, including settings that would disappear, names the agent and environment and explains that publication appends a generation while preserving other agents and previous versions
- **AND** cancellation writes nothing and stale, incomplete, incompatible or unauthorized restores cannot publish

### Requirement: Make agent guidance readable
Studio SHALL render agent helper text, permission reasons, limit notes and result metadata at a proposed minimum of 0.875rem (14px at a 16px root) with at least 4.5:1 text contrast in both themes. Meaning SHALL remain available without color or hover.

#### Scenario: Read guidance at narrow widths
- **WHEN** a user navigates by keyboard at a 320 CSS pixel viewport or with 200% zoom
- **THEN** guidance remains legible and reachable without clipping or page-wide horizontal scrolling, with visible focus and text labels for differences and warnings
- **AND** the stage comparison keeps each setting’s running value and ceiling readable without scrolling sideways

### Requirement: Compatible agent navigation

Studio SHALL maintain agent identity, applicable search state, history and draft protection across navigation and preserve non-agent source routes.

#### Scenario: Open old source bookmarks
- **WHEN** a user follows an agent Source query or supported legacy hash bookmark
- **THEN** resolve to the same agent's Settings without automatically opening files
- **AND** keep eligible non-agent Source links working

#### Scenario: Follow other deep links
- **WHEN** a user follows chat, test, Playground, Versions or References links or navigates history
- **THEN** resolve the appropriate screen and reflect it in the visible navigation including Where used for References

### Requirement: Contextual agent source review

Studio SHALL retain prompt review in Instructions and provide deliberate permission-checked developer review within Settings. It SHALL preserve existing review, save, restore and deployment safeguards without granting additional access.

#### Scenario: Review mapped instructions
- **WHEN** the checkout exposes a mapped agent prompt
- **THEN** keep visual prompt review in Instructions with existing edit restrictions and dirty protection
- **AND** a prompt mapping alone offers no Rust entry

#### Scenario: Review developer files
- **WHEN** authorized checkout paths include the agent's Rust file
- **THEN** Settings offers an identifiable developer entry for that mapping and retains access to eligible related owners
- **AND** contextual review actions resolve to relevant permitted review surfaces without visiting a removed tab
- **AND** read-only, blocked or stale contexts cannot bypass existing write restrictions

#### Scenario: No file access
- **WHEN** a viewer has only structured settings access or lacks file permissions even on a direct review URL
- **THEN** show applicable settings or guidance without exposing unauthorized files, paths or file actions

#### Scenario: Unlinked development
- **WHEN** an authorized unlinked user explicitly requests developer review
- **THEN** keep the generation-bound review and save flow separate from ordinary prompt and settings drafts
- **AND** opening or leaving review never saves, restores, publishes or deploys

#### Scenario: Leave modified review
- **WHEN** a user navigates away from unsaved local source edits
- **THEN** retain the discard guard and keep the edits and destination if cancelled
