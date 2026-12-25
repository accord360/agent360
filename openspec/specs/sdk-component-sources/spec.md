# sdk-component-sources Specification

## Purpose

Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

## Requirements

### Requirement: Complete GTM component ownership
GTM and newly scaffolded projects SHALL place every project-owned component definition and portable default beneath `src/agent360_src/`. Studio SHALL expose every authorized project definition by kind, stable identity, source location and usage with a reviewed edit path. The application host MAY bind the project declaration to environment resources outside that directory. Secrets and runtime payloads SHALL remain excluded.

#### Scenario: Compare a built GTM harness with Studio
- **WHEN** a developer inspects the fully authorized catalog for a GTM fixture build
- **THEN** every project registration resolves to a declared source owner in the tree, including prompts, model choices, limits, triggers, routes, notifications, surfaces, tools, workflow steps and portable settings
- **AND** every non-prompt agent module exports an agent, shared and inline steps identify their true owners, and system-managed resources are distinguished from project files

#### Scenario: Extend the SDK project
- **WHEN** a project registers an additional kind such as a skill or sandbox policy
- **THEN** its authorized definition and review path appear in Studio without a hard-coded five-kind filter, while unmapped or ambiguous ownership fails project validation before a write or deployment

#### Scenario: Edit project-owned harness behavior
- **WHEN** an authorized editor changes a trigger destination or approved model setting in Studio
- **THEN** review identifies the canonical file under the component root and any required wiring changes, preserves unrelated sources and never exports live connection values
- **AND** rebuilding the reviewed tree activates the new definition only through the selected deployment process

### Requirement: Component edits remain portable
Every linked project edit SHALL resolve to a typed source operation with explicit owners and affected paths. The system SHALL cover registered agent, workflow, step, tool, surface, trigger, storage, skill and sandbox policy definitions. Unsupported operations SHALL remain read-only or draft-only with a reason. Runtime job state, secret values and resolved connections SHALL never be exported as portable definitions.

#### Scenario: Change a tool assignment or restore an agent
- **WHEN** an editor changes a registered agent-tool pair or restores an earlier configuration
- **THEN** Studio previews the corresponding project changes and routes them through local apply or remote review without mutating active database overrides

#### Scenario: Create a new definition
- **WHEN** an editor creates a supported SDK component
- **THEN** the plan includes the source definition, explicit registration, required references and any generated ownership changes as one reviewed change
- **AND** a browser-only plan or missing registration cannot appear as a runnable component

#### Scenario: Rename or retire a shared definition
- **WHEN** a rename or retirement would leave a dangling reference, alter another owner's file without permission or overwrite an independent edit
- **THEN** the planner rejects the entire write and preserves the draft and every affected file

#### Scenario: Missing resource writer
- **WHEN** a registered sandbox policy or skill has no safe writer
- **THEN** Studio can show its authorized specification and explains why editing is unavailable without inventing a source file or applying an override

### Requirement: Preserve GTM behavior during migration
The GTM fixture SHALL preserve registered behavior during relocation of its project-owned declarations.

#### Scenario: Migrate the existing GTM layout
- **WHEN** the reviewed migration moves portable defaults, model and trigger declarations into the component tree
- **THEN** a clean fixture build preserves the effective definitions, routing, agent isolation and prior run recovery with updated source paths
- **AND** an independent old default or an unresolved project owner prevents promotion

### Requirement: Portable typed project declaration
GTM and newly scaffolded projects SHALL expose a single project entry point under `src/agent360_src/project.rs` that explicitly composes typed SDK definitions. Declarations SHALL carry stable identities, public contracts, dependencies and ownership. Host installation SHALL validate every reference before making the project available. A supported definition SHALL be usable independently of Studio and deployment credentials.

#### Scenario: Add a tool to a new project
- **WHEN** an author scaffolds a project with the public SDK, exports a typed tool and selects it on one of two agents
- **THEN** the declaration registers one tool, the authorized agent can call it in an offline run and the other agent cannot
- **AND** the CLI, harness and Studio identify the same definition, owner and assignment without a handwritten duplicate catalog entry

#### Scenario: A file exists without registration
- **WHEN** a developer copies an agent file into the tree or inserts a binding entry without declaring the agent
- **THEN** the file cannot create a runnable component or change the active project
- **AND** a duplicate identity, unresolved dependency, wrong reference kind or ambiguous owner prevents partial installation with an actionable diagnostic

#### Scenario: Read the reference application
- **WHEN** a developer follows the GTM project declaration to either agent
- **THEN** one module per agent identifies its prompt, selected model, memory policy, tools, processors and surfaces, and each workflow module exports one graph
- **AND** the model definition creates no unrelated registrations, HR has no Slack access, and no test double or historical implementation appears as an active agent

#### Scenario: Reuse one implementation
- **WHEN** GTM and HR place the same response step in different workflows
- **THEN** the project exposes one reusable definition with two separately identifiable placements and their correct targets, effects and approval policies
- **AND** inline steps retain their workflow owner and a shared source change discloses all affected authorized uses before confirmation

### Requirement: Independently buildable component exports
Each authored component SHALL define and build its own typed export with stable identity, contract, dependencies and behavior or policy. The project SHALL compose these exports. The host SHALL supply trusted runtime dependencies and orchestrate activation. Discovery SHALL read metadata without running component factories.

#### Scenario: Build one definition independently
- **WHEN** a developer builds any registered component with its declared offline dependencies outside the GTM host
- **THEN** its behavior or validated policy, identity and references agree with the assembled project and authorized source manifest
- **AND** building it registers no unrelated component and starts no external work

#### Scenario: Reject a placeholder or invalid dependency
- **WHEN** an export supplies only a scalar, capability flags or a lookup of a prebuilt object, or depends on a missing, incompatible or cyclic reference
- **THEN** the authoring checks fail with the affected component and dependency before installation
- **AND** a checked data file remains valid input to a component that constructs the typed result

#### Scenario: Inspect a project without activating it
- **WHEN** an editor browses, previews or reviews a project
- **THEN** the authorized catalog identifies the component owners and consumers without resolving credentials, opening stores, evaluating models or invoking handlers

### Requirement: Agent-owned typed memory
Each agent SHALL select a typed memory component defining its scope, history bound, retention, read and write policy and logical storage reference. Structured working memory and semantic recall SHALL require explicit selection. Stored facts and retrieval results SHALL remain outside source metadata.

#### Scenario: Change one agent's memory
- **WHEN** GTM and HR use independent definitions backed by the same store and GTM's history window changes
- **THEN** HR retains its policy, GTM retains its verified thread boundary and neither agent can read another agent's or caller's history
- **AND** ordinary chat makes no implicit long-term writes or embedding calls

#### Scenario: Enable scoped facts and semantic recall
- **WHEN** an agent explicitly enables typed working facts and bounded semantic retrieval with compatible dependencies
- **THEN** only authorized schema-valid writes succeed and recall ranks only permitted facts in scope, excluding deleted and expired facts
- **AND** an unavailable store, missing fact schema, invalid retrieval limit or incompatible embedding and index prevents activation before a read or write

### Requirement: Reproducible component ownership
The SDK SHALL derive the portable source index from explicit definitions and their source metadata. The trusted build SHALL reconcile it with harness registrations and content digests. Generated metadata SHALL convey no independent executable authority.

#### Scenario: Regenerate from a clean checkout
- **WHEN** two clean builds of the same project revision use the same locked inputs
- **THEN** they produce identical canonical public identities, contracts, edges and source ownership without a prior database or installation secrets
- **AND** a conflicting hand edit, stale source mapping or unresolved registration blocks verified use of that index

#### Scenario: Move a source file
- **WHEN** a developer moves a workflow implementation and updates its declaration while preserving its stable key
- **THEN** regeneration updates the owner path without inventing a new logical workflow, invalidates old previews and preserves historical release references

### Requirement: Distinguish authored components from supporting records
Studio and the CLI SHALL distinguish project components, configuration and relationships, and system and development records. Counts SHALL reflect authorized definitions. Typed resources MAY be non-executable. Neither listing nor editing SHALL confer execution authority.

#### Scenario: Inspect GTM
- **WHEN** a fully authorized user opens the migrated GTM fixture with the reporting example disabled
- **THEN** two agents, eight active workflows and one qualification tool are individually discoverable, with typed project resources in their corresponding groups
- **AND** prompt values, model selections, bindings, generated schemas, loaders, fixtures and recovery records do not increase authored definition counts

#### Scenario: Inspect with restricted permissions
- **WHEN** a prompt-only editor searches the component tree or follows a previous editor link
- **THEN** the editor can review an authorized prompt, cannot change code or settings, and sees no inaccessible owners through counts, links or error details
- **AND** returning from an editor restores the selected group and search filter

### Requirement: Typed project resources for GTM reporting
The SDK SHALL support explicitly registered data tables, runtime workspaces and sandbox policies with versioned public schemas and typed references. GTM SHALL provide an opt-in qualification report workflow using those resources. Ordinary qualification and HR interactions SHALL retain their existing behavior.

#### Scenario: Inspect an enabled reporting project
- **WHEN** the reviewed GTM declaration includes the reporting example
- **THEN** Studio and the CLI identify the ninth workflow, both named table definitions, the report workspace and sandbox policy with links to their authorized consumers
- **AND** inspecting or editing a definition creates no row, invokes no job and reveals no report content or credential

#### Scenario: Author and test the reporting workflow
- **WHEN** an authorized developer runs the optional workflow with synthetic inputs and the offline SDK fixtures
- **THEN** a validated lead and assessment are recorded through typed handles and the approved renderer returns one scoped report reference
- **AND** an undeclared table, missing workspace, invalid policy or incompatible reference blocks the workflow before its first write

#### Scenario: Preserve ordinary qualification
- **WHEN** a user runs the qualification tool directly, chats with the existing GTM or HR agent or inspects the default project
- **THEN** the reporting workflow performs no implicit persistence, report generation or external delivery
