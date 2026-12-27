# sdk-builtins Specification

## Purpose

Offer reusable SDK definitions for common processing, messaging and scoped resource operations with explicit selection and ordinary application policy.

## Requirements

### Requirement: Select SDK entries explicitly
The SDK SHALL provide independently selectable functions, agents, tool and step presets, workflows, Connected App definitions and MCP server definitions. Listing or importing the catalog SHALL register nothing, select no model and confer no authority.

#### Scenario: Opt into app and server definitions separately
- **WHEN** a developer selects the SDK Calendar app alone and later explicitly registers the Scheduling MCP server referencing it
- **THEN** only selected definitions appear and neither import nor registration activates a service, starts a host, contacts an endpoint, connects an account or creates a grant
- **AND** an absent or incompatible app prevents use of the server without automatically installing a dependency

#### Scenario: Treat custom and bundled entries alike
- **WHEN** an application registers built-in and unbundled app and server definitions through the public SDK
- **THEN** the same duplicate checks, capability validation, scoped discovery, grant requirements, Studio views and denial rules apply to both

#### Scenario: Install without selecting
- **WHEN** an application imports and lists the built-in catalog
- **THEN** its registry, model requests, grants and active workflows remain unchanged

#### Scenario: Select one preset
- **WHEN** an author registers a summary agent with a local name and an allowed model
- **THEN** only explicitly selected dependencies and the named agent appear
- **AND** a missing required dependency or naming collision fails before startup

### Requirement: Process information with typed presets
Authors SHALL be able to assemble summarization and extraction from unstructured input into a supplied schema using the same versioned contracts as project definitions.

#### Scenario: Extract a record
- **WHEN** a selected extraction function runs against text with an approved model and a supplied schema
- **THEN** a valid record reaches the mapped next step while a malformed result produces a schema failure with no downstream delivery

#### Scenario: Request two extraction schemas
- **WHEN** two bindings request different typed outputs from the built-in extraction agent
- **THEN** each validates against its own requested schema and a retry cannot replace the locked shape

#### Scenario: Compose a summary
- **WHEN** a summary agent is used as a tool in one agent and a step in a digest workflow
- **THEN** both uses reference the same version and keep independent descriptions, limits and receipts

### Requirement: Constrain built-in actions
The SDK SHALL offer reply to origin, notify group, memory recall, workspace list, read and write, and a composed digest workflow. Every activity SHALL honor the same policy, identity, approvals, limits, isolation and effect accounting as a custom binding. A built-in SHALL receive the same operation-specific authorization checks as custom logic.

#### Scenario: Use a preset after shared retrieval
- **WHEN** a company lookup uses an approved shared connection and invokes a preset that needs another service
- **THEN** the preset cannot reuse the lookup credential and requires its own independently authorized dependency
- **AND** a missing personal grant never causes the preset to switch to a shared connection

#### Scenario: Send a digest once
- **WHEN** a selected digest workflow summarizes records and notifies an explicitly authorized group through a test transport
- **THEN** each authorized destination receives one logical notification across retries and a reply action remains restricted to its verified origin

#### Scenario: Restrict reads and writes
- **WHEN** an agent can recall its own memory and read a specified workspace but lacks write or delivery access
- **THEN** permitted reads stay in scope and attempts to access another scope, escape the workspace, write or send are refused before the effect

#### Scenario: Inspect safely
- **WHEN** a draft uses a built-in with live effects
- **THEN** only authorized simulation runs and missing fixtures cannot activate real actions

### Requirement: Audit all GTM component selections at the project root
GTM project.rs SHALL explicitly select each SDK built-in separately from local definitions and pass registered handles into consumers. Graphs, macros and blanket packs SHALL NOT implicitly install dependencies or grant access.

#### Scenario: Follow a reply from registration to both flows
- **WHEN** a developer inspects GTM project.rs and follows the SDK Reply selection
- **THEN** the contextual workflow and step views show one SDK origin with links to the registered GTM and HR workflow placements and both can reply to their verified origin under ordinary policy

#### Scenario: Remove or omit a selection
- **WHEN** a registered workflow references an omitted SDK entry
- **THEN** project validation identifies the missing dependency before dispatch and all other unselected entries remain undiscoverable and unusable

### Requirement: Select Slack Message once
The SDK SHALL offer a reusable Slack Message trigger preset without installing a channel, granting access or starting a listener.

#### Scenario: Reuse a message preset
- **WHEN** a developer selects Slack Message once and binds it to two agent workflows
- **THEN** channel wiring shows one preset with two authorized usage links, while the route settings remain separate
- **AND** selecting the preset alone neither activates ingress nor authorizes a call

### Requirement: Derive only authorized long-term memory tools
An agent bound to explicitly selected AgentMemory SHALL receive Recall for enabled long-term reads and Store for enabled long-term writes independently, subject to current grants. These tools SHALL require no manual tool selection. Inspection SHALL show derived origin and scope. Overlapping manual names SHALL fail validation.

#### Scenario: Restrict effective memory tools
- **WHEN** history-only, read-only, write-only and read-write agents inspect the same project
- **THEN** authorized agents respectively receive neither tool, Recall, Store or both, and an unbound agent or unauthorized user gains nothing
- **AND** callers cannot read or write another agent's or user's facts, expired or deleted records, or data after revocation

#### Scenario: Commit memory once
- **WHEN** a Store request is malformed, denied or attached to a failed or cancelled response
- **THEN** it persists no fact
- **AND** a valid authorized request commits only after success, rechecks scope and retention and cannot duplicate or restore a deleted fact on retry

### Requirement: Select typed workflow controls explicitly
The SDK SHALL provide Conditional, Parallel, Collect, For Each and Iterate as individually selectable typed steps. Workflows SHALL own topology, placements, error policy and bounds. Validation SHALL reject missing selections, incompatible edges or joins, duplicate branches and invalid limits before any effect.

#### Scenario: Choose one path and join parallel work
- **WHEN** Lead Intake branches on qualification and Demo Follow Up completes Discovery before Agenda
- **THEN** Conditional enters only the chosen path, Parallel schedules independent work and Collect receives each typed result once in declaration order
- **AND** a failed required branch cannot produce a successful partial join

#### Scenario: Traverse or repeat safely
- **WHEN** For Each receives an empty list, a bounded lead audit or an excessive request
- **THEN** empty input performs no calls, accepted items respect concurrency and produce ordered results or indexed failures, and excessive input is rejected before dispatch
- **AND** Iterate returns an initially complete seed unchanged, stops on the predicate and fails if another iteration would exceed its declared bound

#### Scenario: Recover a control step
- **WHEN** cancellation or interruption occurs after a branch, list item or loop iteration has a durable result
- **THEN** no fresh work starts while cancelled and authorized recovery retains decisions, position, budgets and completed receipts without replaying their effects

### Requirement: Call a selected agent without implicit delivery
The SDK SHALL provide an individually selectable Call Agent step. Each use SHALL bind a named agent, typed request and result, allowed actions, model limits and explicit effect and approval policy. Generation SHALL have no implicit reply or notification.

#### Scenario: Use one step with distinct targets
- **WHEN** GTM and HR select the same SDK operation with different named agents
- **THEN** each resolves the intended agent and its approved profile within the pinned project, preserves independent permissions, validates the result and exposes one shared definition with distinct usage paths
- **AND** an unselected, foreign, wrong-kind or incompatible target or a request exceeding caller grants fails before any model or tool call

#### Scenario: Review before invoking a model
- **WHEN** a GTM generation request requires approval
- **THEN** the model and its tools receive no calls before approval, denial or cancellation terminates safely and resume rechecks authority
- **AND** completed generation alone never sends a message, including on the non-chat webhook path

### Requirement: Treat generation as a recoverable effect
A model-capable call SHALL reject a pure effect declaration. The host SHALL distinguish pre-dispatch failure, known completion and uncertain external outcomes, retaining operation identity, budget, child lineage, validated results and receipts across recovery.

#### Scenario: Recover after completion
- **WHEN** a worker restarts after a recorded generation result but before an authorized subsequent Reply
- **THEN** recovery reuses the same result and tool receipts for the same placement and sends at most one permitted reply, without a second generation or approval

#### Scenario: Resolve uncertainty safely
- **WHEN** a provider may have accepted a request but there is no verifiable result
- **THEN** the run requires reconciliation unless a verified adapter contract safely resolves that same operation, and unsupported retries cannot issue a new call, tool effect or delivery
- **AND** a demonstrably pre-dispatch failure may retry under the original pin, current authorization and remaining limits
