# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Inspect agents and workflows in context
Studio SHALL present authorized prompt revisions and editing under agent Instructions, and render workflow transitions from the registered graph. Steps SHALL be a searchable library within Workflows, with one entry per explicitly identified definition version and permitted usage links. Unidentified registrations SHALL remain separate.

#### Scenario: Navigate a composed workflow
- **WHEN** a developer opens a workflow with tool, agent, and nested workflow calls
- **THEN** Studio shows directed transitions and branch labels, links visible targets and provides step inspection without exposing executable code

#### Scenario: Publish instructions
- **WHEN** an operator opens a legacy agent prompt link
- **THEN** Studio opens the authorized agent Instructions tab with the same revision, review, publish and local sync permissions

### Requirement: Triggered Workflows collection
Studio SHALL list each authorized registered route in a searchable Triggered Workflows collection within Workflows, including internal user-message routes, without changing dispatch or presenting browser drafts as registrations.

#### Scenario: Multiple triggers for one workflow
- **WHEN** an agent message route and a webhook route target the same workflow
- **THEN** each has a distinct entry identifying its trigger and workflow, and both links open the same existing workflow definition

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
