# Spec Delta

## ADDED Requirements

### Requirement: Discover reusable definitions by task
Studio SHALL support discovery and reuse directly in Agents, Workflows, Tools and MCP Servers without an Advanced or Registry page. It SHALL show understandable labels, purpose, contracts, effects, authorized where-used relationships and appropriate actions. Routine views SHALL exclude generic inventory counts, source paths, internal keys and Git panels.

#### Scenario: Find a qualification workflow
- **WHEN** an editor searches for qualification from Workflows or the GTM tool picker
- **THEN** one eligible workflow provides a summary, input and result, dependencies and links to its GTM tool and lead intake placements
- **AND** the editor can inspect each placement separately and navigate to permitted executions without confusing them with definitions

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

## MODIFIED Requirements

### Requirement: Navigate Studio by task
Studio SHALL make Agents, Workflows, Tools and Runs & traces directly accessible alongside Dashboard. It SHALL keep project and environment visible, offer MCP Servers and contextual reuse in the named collections, group technical diagnostics under Project Settings → Diagnostic catalog and present settings at the relevant agent, tool or workflow. It SHALL preserve authorized deep links and scoped selection across refresh, Back and Forward.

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
