# workspace-project-storage Specification

## Purpose

Switch projects, change Coding Agents retention and verify GTM source, receipts, conversations and deployment selection remain untouched.

## Requirements

### Requirement: Shared CLI and Studio project selection
The CLI and Studio SHALL resolve the same authorized projects, stable IDs, application targets and roots from a versioned workspace manifest. A selected project SHALL own its component tree, bindings and draft scope. A multi-project workspace SHALL require explicit selection for edits, execution and deployment. Existing standalone SDK applications SHALL remain usable.

#### Scenario: Choose Coding Agents in a monorepo
- **WHEN** a developer selects Coding Agents in either interface with GTM Agents in the same repository
- **THEN** both resolve the same project and show its own component tree and storage definitions even when component keys match
- **AND** a confirmed project edit changes only the authorized Coding Agents paths

#### Scenario: Reject ambiguous selection
- **WHEN** selection is absent at a multi-project root, the manifest contains duplicate or overlapping roots, or the requested project is unauthorized
- **THEN** the operation stops before opening stores, writing files or starting workers without disclosing inaccessible projects

#### Scenario: Switch projects during review
- **WHEN** a user switches from GTM Agents to Coding Agents or the source mapping changes after preview
- **THEN** the previous confirmation cannot be applied, the original draft stays scoped to GTM and Studio reloads only the authorized destination context

### Requirement: Project-owned storage components
Each linked project SHALL register storage specifications in `src/agent360_src/storage/` with logical roles, adapter constraints, durability, retention and binding references. Studio SHALL expose authorized storage specifications and dependencies through the component tree and the same Git review flow as other components. Connection details and stored data SHALL stay outside Git.

#### Scenario: Inspect a store before launch
- **WHEN** authorized Studio and CLI users inspect a project with storage and agent memory components
- **THEN** they see the same logical store, permitted providers, declared roles and consumers without activating the factory or resolving credentials
- **AND** no backend connection, row read, memory lookup or migration occurs

#### Scenario: Review a storage change
- **WHEN** an authorized editor changes the Coding Agents artifact retention policy
- **THEN** Studio shows the proposed project-relative Git diff, affected bindings and migration impact without changing GTM files or moving or deleting any data

### Requirement: Component-owned storage construction
Each registered storage component SHALL build its configured runtime store from validated, scoped bindings or explicitly validate and reuse a supplied store. The launcher SHALL orchestrate construction and lifecycle. The installed project SHALL use the resulting handles for their declared roles.

#### Scenario: Activate a GTM storage component
- **WHEN** a developer launches GTM with an authorized in-memory fixture, SQLite path or PostgreSQL binding
- **THEN** the registered primary component builds the selected adapter once for the activation and the harness uses its handles for each assigned role
- **AND** a second role sharing the binding opens no additional store and a distinct binding remains independent

#### Scenario: Supply a compatible existing store
- **WHEN** a trusted host supplies a store that meets the component's declared requirements
- **THEN** the component validates and reuses that handle without opening a competing connection or taking ownership of its shutdown

#### Scenario: Reject an incomplete activation
- **WHEN** selectors conflict, a required binding is absent, the adapter fails to open or a dependent component fails to build
- **THEN** the launcher admits no work on the incomplete graph, releases newly owned resources exactly once and preserves borrowed stores and the active deployment
- **AND** live Slack cannot start with volatile storage and diagnostics expose no secrets

### Requirement: Bind memory to its declared storage
Each agent memory component SHALL construct its runtime policy using only its declared, authorized store capabilities. Sharing storage SHALL preserve project, agent, caller and applicable thread boundaries. Enabled working memory and semantic recall SHALL honor their policy and dependency constraints.

#### Scenario: Reopen independent agent memories
- **WHEN** GTM and HR reopen a shared durable store after restart with overlapping thread identifiers
- **THEN** each agent retrieves only its permitted history and facts under its own policy and changing one policy leaves the other's behavior unchanged
- **AND** expired or deleted facts remain excluded from recall

#### Scenario: Resolve optional memory features
- **WHEN** working memory or semantic recall is enabled without its required authorized storage, schema or compatible retrieval dependencies
- **THEN** activation fails before processing a turn or writing data
- **AND** a project with those features disabled opens no optional adapter or embedding connection

### Requirement: Isolated storage resolution for deployed projects
The launcher SHALL verify the selected project's storage policy, capabilities and environment bindings before admission. Shared backends SHALL isolate all state by tenant, project, application and environment. A release SHALL identify its storage policy revision and logical bindings without storing secrets. Incompatible changes SHALL require an explicit migration and recovery decision.

#### Scenario: Share infrastructure without sharing project data
- **WHEN** GTM Agents and Coding Agents use the same physical backend and identical run, thread or object keys
- **THEN** neither can read, mutate, resume or delete the other's data and each reports only its own storage readiness and references

#### Scenario: Refuse incompatible storage
- **WHEN** required durability, isolation, a store binding or a compatible migration is missing on promotion or rollback
- **THEN** admission fails without switching storage, falling back to memory or disrupting other projects and the last verified deployment remains selected

#### Scenario: Recover after a project-specific change
- **WHEN** a new Coding Agents storage revision is activated while earlier runs remain pending
- **THEN** authorized continuations use their pinned compatible bindings or report that recovery is blocked, and GTM's active release, conversations and Slack receipts are unchanged

### Requirement: Project-owned application tables
The selected project SHALL bind versioned, typed application tables with scoped keys, constraints and operation-specific grants. Git and Studio source review SHALL carry schemas and migration intent. Business rows, receipts and report contents SHALL remain in authorized operational storage.

#### Scenario: Persist a synthetic lead and qualification
- **WHEN** the authorized reporting workflow records a valid assessment
- **THEN** one lead in `leads` and one related result in `lead_qualifications` are persisted with a scoped receipt in one atomic operation
- **AND** retries return the same result, conflicting reuse fails and a new authorized assessment preserves earlier history

#### Scenario: Enforce scope and atomicity
- **WHEN** a caller references a foreign lead, lacks write access or fails between the two writes
- **THEN** no partial record or successful receipt remains, and neither a matching company name nor a reused ID discloses another project's data

#### Scenario: Review a table migration
- **WHEN** a schema editor changes a required field or relationship
- **THEN** review shows the definition diff, affected consumers and migration impact without revealing rows or modifying storage
- **AND** activation of an incompatible schema requires an authorized migration and verified recovery path for pending work

### Requirement: Isolated reporting workspaces and sandboxes
The reporting workflow SHALL resolve a scoped workspace and a bounded sandbox for its approved renderer. The job SHALL have only authorized inputs and outputs. Definition access alone SHALL grant no job, file, row or artifact privileges.

#### Scenario: Generate and recover a report
- **WHEN** rendering fails after a qualification commits and the operation resumes after restart
- **THEN** the job reuses the persisted assessment and reconciles any completed artifact before retrying, leaving one qualification and one accepted report
- **AND** a different tenant, project or unauthorized user cannot retrieve the output

#### Scenario: Violate the policy
- **WHEN** a job requests an undeclared path, network access, excessive output or exceeds its deadline or loses its grant
- **THEN** the operation is denied or terminated within policy, temporary access is revoked and cleanup leaves sibling jobs and committed business data intact
- **AND** a missing adapter never causes unisolated execution
