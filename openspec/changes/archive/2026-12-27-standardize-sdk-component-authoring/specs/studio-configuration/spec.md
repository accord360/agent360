# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
