# Spec Delta

## ADDED Requirements

### Requirement: Own reusable settings at their typed source
Each named component SHALL provide its settings and validation at its source. The project SHALL list named selections and inline trigger destinations only. Consumers SHALL own other references. Source tooling SHALL derive ownership and supporting records without a parallel hand-maintained registration list.

#### Scenario: Build related tables and storage
- **WHEN** an author declares leads, lead_qualifications and primary storage as named typed exports
- **THEN** independently building them exposes typed rows, the assessment-to-lead relationship, role bindings, allowed adapters and durability requirements before any store is opened
- **AND** an incompatible relationship, missing role, duplicate selection or non-durable report setup fails without writing a row

#### Scenario: Configure history independently from lasting knowledge
- **WHEN** GTM and HR each keep eight recent messages on the same logical storage
- **THEN** trimming preserves tool and result pairs, GTM respects thread scope and neither user nor agent can read the other's history
- **AND** persistent facts, semantic reads, indexing and automatic writes stay off until individually selected and authorized

#### Scenario: Select memory without granting access
- **WHEN** the project selects GTM and HR memories and each agent references its own selection by name
- **THEN** each memory declaration owns its short-term history and separately disabled long-term settings, with no automatic read or write grant
- **AND** missing, foreign, unselected or unauthorized references fail before reading history or storing knowledge

#### Scenario: Exercise independent memory permissions
- **WHEN** an authorized caller can recall but cannot write persistent facts with a configured retention bound
- **THEN** only in-scope unexpired records are readable and writes, deleted records, foreign history and unauthorized retrieval remain blocked
- **AND** missing identity, schemas, required storage or embedding prerequisites fail before the affected operation

#### Scenario: Rebuild after moving a component
- **WHEN** authors move a profile to `model_profiles/` or replace an answer adapter with the selected SDK operation
- **THEN** two clean builds yield matching canonical owners and edges, active usage links resolve to the new declarations and stored releases keep their original maps
- **AND** review shows affected files and consumers, stale or forged maps fail and no generated record, SDK body, secret or runtime data becomes an editable source

### Requirement: Derive source ownership and review scope
The SDK SHALL derive source and authorization metadata for selected components, referenced settings and individual trigger destinations. Migration SHALL account for all ten hand-written GTM supporting records, preserve review restrictions and separate inactive or historical evidence from editable definitions.

#### Scenario: Select by name once
- **WHEN** a project selects typed memory, storage, step bodies and supporting settings
- **THEN** each selection derives its owner without repeating the path, a second public schema name or hand-authored loader records
- **AND** source review retains the applicable writer permission for every editable owner, rejects ambiguous ownership and excludes inactive recovery and obsolete mappings from active use

#### Scenario: Check the generated owner index
- **WHEN** source inspection runs on the migrated GTM example
- **THEN** limits, Studio defaults, triggers, destinations, inputs and referenced offline providers resolve to the approved owners, both manual loaders and the graph helper disappear from active records and legacy recovery stays historical
- **AND** read-only sources cannot be edited through a containing file, related selection or stale declaration

#### Scenario: Change one approved destination
- **WHEN** a reviewer inspects a destination change from either endpoint
- **THEN** the same proposal identifies the exact pair in `project.rs`, both affected usages and the checkout revision, with no editable second map
- **AND** concurrent edits, neighboring changes outside the approved span, stale permissions or unverified build evidence prevent application and the active deployment remains unchanged

## MODIFIED Requirements

### Requirement: Typed project resources for GTM reporting
The SDK SHALL support explicitly registered data tables, runtime workspaces and sandboxes with versioned public schemas and typed references. GTM SHALL provide an opt-in qualification report workflow using those resources. Ordinary qualification and HR interactions SHALL retain their existing behavior.

#### Scenario: Use one Sandbox concept
- **WHEN** an author defines a Sandbox, selects it and opens the same component in Studio
- **THEN** the SDK exposes `Sandbox`, `#[sandbox]` and `sandbox` and Studio shows Sandbox with timeout, networking and resource settings
- **AND** no separate policy type, alternate public alias or second editor is required or available and historical release references still resolve safely

#### Scenario: Inspect an enabled reporting project
- **WHEN** the reviewed GTM declaration includes the reporting example
- **THEN** Studio and the CLI identify the `lead-qualification-report` workflow by stable name, both named table definitions, the report workspace and Sandbox with links to their authorized consumers
- **AND** inspecting or editing a definition creates no row, invokes no job and reveals no report content or credential

#### Scenario: Author and test the reporting workflow
- **WHEN** an authorized developer runs the optional workflow with synthetic inputs and the offline SDK fixtures
- **THEN** a validated lead and assessment are recorded through typed handles and the approved renderer returns one scoped report reference
- **AND** an undeclared table, missing workspace, invalid sandbox settings or incompatible reference blocks the workflow before its first write

#### Scenario: Preserve ordinary qualification
- **WHEN** a user runs the qualification tool directly, chats with the existing GTM or HR agent or inspects the default project
- **THEN** the reporting workflow performs no implicit persistence, report generation or external delivery

#### Scenario: Limit the sandbox to its consumer
- **WHEN** rendering is enabled in an authorized report run
- **THEN** only render-report can use report-builder in lead-reports with networking disabled, a 1000 ms timeout, 512 input bytes, 1024 output bytes and 900000 ms artifact lifetime
- **AND** excessive input, output, duration or expired, foreign or revoked access fails closed, and retry after a render failure preserves one assessment and a single successful operation receipt
