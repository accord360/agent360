## MODIFIED Requirements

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

## ADDED Requirements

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
