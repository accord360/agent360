# example-app-organization Specification

## Purpose

Provide a readable, centralized application declaration with modular executable
implementations that developers can find, test and explicitly register.

## Requirements

### Requirement: Locate implementations by responsibility and configuration in one place

GTM SHALL group component sources by kind under `src/agent360_src/`. Agent modules SHALL own prompt defaults, policy and surface selections. Web and Slack declarations SHALL live under `channels/` and preserve their runtime surface IDs. Workflow modules SHALL own topology and review settings. `project.rs` SHALL compose typed component exports. The host outside the tree SHALL supply launch settings and authorized bindings.

#### Scenario: Add a workflow definition
- **WHEN** an author adds an executable workflow entry under workflows/
- **THEN** the project references its typed declaration and the workflow module shows the ordered steps and approvals

#### Scenario: Find enabled channels
- **WHEN** a developer opens the GTM and HR agent sources
- **THEN** GTM selects Web and Slack, HR selects Web only and connection setup remains shared

#### Scenario: Browse component sources
- **WHEN** an author opens `src/agent360_src/`
- **THEN** the author sees agents, workflows, steps, tools and channels in sibling folders, with each definition owning its associated inputs
- **AND** every file in agents outside prompts exports an agent

#### Scenario: Resolve Studio source paths
- **WHEN** Studio looks up a configured component source
- **THEN** its binding points to the current project file and retains the component's existing identity

### Requirement: Explicit typed application composition

Each project component SHALL construct its typed export through the public SDK.
Application assembly SHALL use those exports and shared bootstrap. Duplicate identifiers
and unresolved agent, workflow, policy or trigger references SHALL fail validation.
A dedicated triggers/ or services/ category collection SHALL not be required.

#### Scenario: Extend the application

- **WHEN** an author adds a component registration to the central declaration
- **THEN** the executable enters the validated registry without implicit global inventory

#### Scenario: Reject invalid references

- **WHEN** a declaration supplies a duplicate key or unregistered reference
- **THEN** startup rejects the application with a diagnostic

#### Scenario: Wire storage services

- **WHEN** the application launches with a configured or supplied backend
- **THEN** bootstrap invokes the registered storage component with approved bindings to build or validate the selected store and supply run, conversation, memory and Slack state capabilities
- **AND** the host manages lifecycle and authorized access without duplicating the component's provider policy or opening an additional store

### Requirement: Reuse typed steps across workflows

The example SHALL share reusable typed step implementations while explicitly
selecting each workflow's targets, effects, transitions and approval policy.

#### Scenario: GTM and HR reuse an answer step

- **WHEN** both workflows execute
- **THEN** they use the same answer handler with separate configured targets and reviewers

### Requirement: Preserve current behavior and disclose version boundaries

The example SHALL retain lead qualification, its HR companion, current CLI/API,
Compose, per-agent Slack isolation and trusted identity behavior. Current-compatible
runs SHALL reopen. Approved package/application/env renames and graph-v2 checkpoint
changes SHALL be documented without claiming automatic migration of old state.

#### Scenario: Reopen current example runs

- **WHEN** a developer reopens a compatible GTM agents run
- **THEN** workflow selection, output, approval and attempt history remain available

#### Scenario: Keep connection ownership

- **WHEN** the example previews a manifest or accepts verified Slack ingress
- **THEN** the GTM connection uses its configured credential namespace, callbacks and explicit user links, and HR remains Web-only

### Requirement: Inspectable GTM showcase
The GTM example SHALL register executable local examples for chat, webhook and cron dispatch, routing, parallel branches, ordered iteration, nested workflows, approvals and failures without requiring outbound communication for fixture tests.

#### Scenario: Inspect and execute the showcase
- **WHEN** a developer inspects registered examples and exercises the local fixtures
- **THEN** Studio exposes their actual graph and bindings and can inspect recorded runs and traces without initiating external delivery

### Requirement: Runnable GTM SDK example

The repository SHALL demonstrate the simplified SDK in GTM Agents. Its guide
SHALL include credential-free test commands and explain live Gemini network and credential requirements.

#### Scenario: GTM and HR composition
- **WHEN** a developer runs GTM fixture tests
- **THEN** the shared host preserves the GTM and HR policies, lead validation, approvals, thread scope and Slack access restrictions without requiring a cloud key

### Requirement: Tested GTM interfaces

The GTM application SHALL use the simplified public API in runnable source
and guides. Its guide SHALL show the supported SDK and terminal paths,
including authenticated HTTP requests and responses for hosted chat.

#### Scenario: Follow the GTM guide
- **WHEN** a developer runs the documented live CLI and HTTP chat examples
- **THEN** both reach the same agent policy, expose usable correlation identifiers and permit inspection of the resulting runs

### Requirement: Keep one concise GTM inventory
GTM SHALL explicitly select SDK and project declarations in one project file. Its only trigger-to-workflow associations SHALL be inline named trigger and workflow pairs. Agents SHALL name their channels, tools, memory, processors and profiles. Channels SHALL own transport settings. Workflow sources SHALL own placements. A project SHALL need neither an application assembly file nor a second module inventory.

#### Scenario: Review the entire GTM selection
- **WHEN** a developer inspects the project entry point
- **THEN** it contains necessary imports, declaration framing, project settings, named selections and inline pairs, with no component-local overrides, runtime conditions, loaders, configuration closures, role conversions, handlers or channel bindings
- **AND** no separate triggered workflow folder, editable destination file or reverse registration is needed and selection alone enables no listener, delivery, store provisioning or grants

#### Scenario: Select Slack once
- **WHEN** GTM references the explicitly selected Slack channel
- **THEN** the channel supplies its typed incoming message event and supports an explicit channel-local override using the selected user message type without a second Slack-specific preset
- **AND** incompatible event kinds fail validation, metadata retains each authorized usage path and no connection, grant, listener, reply or delivery occurs without independent verified activation

#### Scenario: Distinguish a trigger from its workflow destination
- **WHEN** an author explicitly selects the SDK CRON, WEBHOOK, USER_MESSAGE and USER_ACTION types, then selects named uses of the required types
- **THEN** the configured trigger owns schedule or verification settings and has no workflow destination without a `triggered_workflow(name => workflow)` pair
- **AND** a standalone `trigger(name)` cannot accept a workflow destination and selection alone activates no listener or grant

#### Scenario: Require all selections before wiring
- **WHEN** Daily Capacity references CRON and multiple independent named triggers reference WEBHOOK
- **THEN** each pair requires both a selected configured trigger and workflow plus a selected underlying SDK type, preserving each trigger's distinct settings and identity
- **AND** a missing or incompatible type, raw type used as an endpoint, missing configured use or unselected destination fails without installation or execution, including channel use without USER_MESSAGE

#### Scenario: Preserve all four existing routes
- **WHEN** the migrated project resolves daily-capacity, gtm-webhook, lead-import and discount-request
- **THEN** their destinations are capacity-plan, gtm-flow, lead-audit and discount-review respectively with existing trigger filters, identities, connection choices, durable routing keys and approval checks intact
- **AND** the opt-in notification webhook and channel messages keep their independent semantics without additional workflow pairs

#### Scenario: Reject unsafe associations before activation
- **WHEN** an endpoint is missing, unselected, wrong-kind, outside the project, input-incompatible or ambiguous, or a pair duplicates or conflicts with another active mapping
- **THEN** build reports the owning declaration and invalid reference without activating any listener or changing a release
- **AND** distinct compatible triggers can still use the same workflow with independent subject and connection policies

### Requirement: Teach agent behavior in one place
Each GTM example agent SHALL have one named declaration with its prompt, permitted capabilities and profile references. The optional typed handler SHALL express agent-specific behavior. Channel configuration, workflow-specific decisions and reusable processor hooks SHALL each have one clear owner.

#### Scenario: Compare GTM and HR
- **WHEN** authors inspect both agents and the selected channels
- **THEN** GTM opts into Slack and Web and its qualification tool and handler, HR uses the default model path with Web alone and no placeholder handler, and both retain model budgets and independent memory
- **AND** Slack installation, verified event rules, private reply restrictions and the offline-only exception remain outside the agent body

#### Scenario: Use only proven qualification results
- **WHEN** the authorized intake binding passes its recorded assessment to sales review
- **THEN** the review consumes one verified result without invoking the qualifier again, keeps any approval requirement and preserves the result on resume
- **AND** caller text, matching step names, a disabled tool, forged payloads or a copied result from another run, subject, placement or release cannot prove provenance

#### Scenario: Keep follow-ups specific
- **WHEN** a user asks about the verified assessment in the same authorized conversation
- **THEN** the agent can answer without asking for known inputs or qualifying again, and normal messages still reach the guarded model
- **AND** changed or ambiguous facts require fresh validation or clarification and a processor cannot bypass the handler's scope, cancellation or tool policy

### Requirement: Keep orchestration legible in the project
Example workflows SHALL own business transitions with public typed operations. Ordinary project files SHALL omit generic node builders, transport loops, raw engine adapters and retired graph implementations. A new project SHALL require no reporting, sandbox or legacy boilerplate.

#### Scenario: Preserve branching and approvals
- **WHEN** the migrated lead intake takes each outcome and Discount Review receives 10, 11 and invalid percentages
- **THEN** nurture and approved sales paths retain their original behavior, only the higher valid discount needs review and invalid input fails before approval or delivery

#### Scenario: Preserve parallel and iterative semantics
- **WHEN** Demo Follow Up joins out-of-order completions, Batch Follow Up runs child plans, Lead Audit sees partial failures and Capacity Plan computes its range
- **THEN** named joins, ordered results, concurrency, error collection, review points and execution bounds match the prior graphs, including empty and maximum-size cases

#### Scenario: Preserve report and trigger boundaries
- **WHEN** a developer enables the report and inspects the schedule, webhook definitions and source-managed routes
- **THEN** only the explicit report path can persist and render, a repeat cannot duplicate rows, and trigger identity, reviewed filters, time zone, destinations and authentication checks remain effective
- **AND** retired, unsigned where signatures are required, invalid or unauthorized events cannot start work

#### Scenario: Upgrade with pending work
- **WHEN** a previously admitted workflow, tool receipt, iteration or approval resumes after migration or rollback
- **THEN** its matching historical graph, subject, policy checks and outstanding work remain available from equivalent migrated state or a retained pinned release without offering retired implementations to new runs
- **AND** unavailable history stops safely without substituting a new definition

### Requirement: Remove superseded authoring paths safely
The SDK and example release SHALL eliminate verified unused code, aliases, stale metadata, fixtures and instructions. Required contracts and state SHALL migrate to canonical representations before retirement. An unverified consumer or unsafe conversion SHALL block removal with an actionable reason.

#### Scenario: Classify before deleting
- **WHEN** the release audit examines an old export, loader, answer adapter or notification graph
- **THEN** it checks source, generated references, downstream examples, public commitments, retained deployments, approvals, checkpoints and receipts before recording deletion or a migration with an exit condition
- **AND** a clean build cannot discover deleted definitions, stale source links, unused fixtures or superseded instructions

#### Scenario: Resume and roll back a populated upgrade
- **WHEN** an interrupted conversion is repeated on stored historic and current work, including a pending approval and a partially delivered group
- **THEN** validated conversions preserve original evidence, identities, authority boundaries, ordering, child and receipt keys and enable one safe continuation without duplicate effects
- **AND** unsupported records remain intact, block unsafe cutover and identify affected versions for recovery from the verified backup or original release

#### Scenario: End a public transition
- **WHEN** the declared breaking version removes superseded public imports
- **THEN** the supported migration example compiles on the replacement API with equivalent behavior and the release report lists every removal and remaining blocker without retaining parallel implementations

### Requirement: GTM uses standard startup
GTM SHALL match the starter one-line launch!() entry and eliminate deployment module dependencies in production and tests.

#### Scenario: Preserve operational behavior
- **WHEN** operators use demo, inspection, Slack and release commands after migration
- **THEN** demo approval and identity policies, verified Slack linking and delivery restrictions, release hashes and pinned recovery remain available
- **AND** restarting a compatible release preserves pending approvals and avoids duplicate deliveries

### Requirement: Infer SDK trigger types
Configured triggers and channels SHALL select their SDK behavior without separate built-in trigger declarations. Only configured triggers, channels and explicit pairs SHALL create project-specific routing entries.

#### Scenario: GTM registers only named triggers
- **WHEN** GTM selects daily capacity, GTM webhook, lead import, discount request and notification test
- **THEN** the SDK validates their configuration, retains all four explicit workflow destinations and resolves channel events without extra trigger registrations

### Requirement: Agent-owned memory

GTM and HR SHALL attach named memory policies directly to their agent declarations. Selecting an agent SHALL include its policy and source evidence without a standalone project memory registration.

#### Scenario: Selecting agents with distinct memory
- **WHEN** the project selects GTM and HR
- **THEN** both retain their original storage, history and thread scope with separate policy identities
