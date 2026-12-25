# git-settings-snapshots Specification

## Purpose

Index a change from four to eight model calls, keep four active and reproduce both versions from their verified manifests.

## Requirements

### Requirement: Searchable component specifications per release
Each verified build SHALL produce an immutable, schema-versioned catalog from its SDK registrations and source manifest. The database SHALL index all component identities, revisions, release membership, permitted source references, typed settings, contracts and edges. Active, candidate and historical queries SHALL enforce current access. Index changes SHALL never change execution.

#### Scenario: Reproduce the project on an empty deployment
- **WHEN** the same verified build is indexed into an empty authorized environment without importing another environment's database
- **THEN** the portable component keys, public specification digests and dependency relationships match the verified manifest
- **AND** drafts, conversations, approvals, credentials and audit history are neither copied nor inferred from Git

#### Scenario: Index all registered kinds
- **WHEN** a release registers agents, prompts, tools, workflows, steps, surfaces, triggers, skills and sandbox policies including a shared step
- **THEN** each definition is discoverable once by scoped identity with its permitted configuration and references, and both workflow usages resolve to the same step revision
- **AND** unauthorized readers cannot infer hidden entries, owners, draft contents or source locations from counts, results or errors

#### Scenario: Retry or interrupt indexing
- **WHEN** ingestion repeats, fails partway, receives conflicting content for one build identity or encounters an unresolved edge
- **THEN** identical retries converge without duplicate revisions and invalid or incomplete candidates remain unavailable for activation
- **AND** the previous complete snapshot continues serving without a partially updated component graph

#### Scenario: Retire and recover
- **WHEN** a newer release retires a component and the derived search index is rebuilt
- **THEN** active search excludes the retired component, authorized prior runs still resolve its pinned specification, and reconstruction leaves run records, approvals, release selection and audit history intact

#### Scenario: Database content contradicts Git
- **WHEN** a linked deployment restarts with a database override or indexed specification that conflicts with its verified release, including while Git is unreachable
- **THEN** the worker ignores any independent override, rejects a mismatched snapshot for admission and reports drift
- **AND** only a verified retained artifact with its matching snapshot can serve, and rebuilding the index restores the reviewed definition without changing Git or losing run history

### Requirement: Portable settings flow from Git to the database
A verified build SHALL resolve each portable setting from the reviewed SDK declarations and mapped project files into a complete immutable database snapshot. Each value SHALL identify its source owner, component revision and build. Only activation MAY change the selected snapshot. Studio SHALL distinguish draft, source, candidate, active and run-pinned values under current read permissions.

#### Scenario: Save and merge without deploying
- **WHEN** the active model-call limit is four and an editor proposes eight, merges the reviewed change and indexes a verified build
- **THEN** the candidate reports eight with the reviewed commit and the active snapshot still reports four
- **AND** neither saving, pushing, merging, indexing nor restarting the current build changes the active value

#### Scenario: Resolve a run across deployment and rollback
- **WHEN** a test environment selects the verified snapshot containing eight and later reselects the snapshot containing four
- **THEN** a root started before the switch retains four, one started between activations retains eight and one started after rollback uses four
- **AND** each run still obeys current access revocation and operational safety limits

#### Scenario: Distinguish an omitted setting from an invalid setting
- **WHEN** a reviewed source removes an optional override with a declared SDK default
- **THEN** the candidate records the declared default and its owner instead of retaining the previous deployed override
- **AND** a missing required setting, ambiguous owner or invalid typed value blocks candidate readiness and preserves the previous active snapshot

#### Scenario: Rotate a secret
- **WHEN** an operator rotates a credential behind an unchanged authorized logical reference
- **THEN** the environment resolves the replacement credential at use without storing its value in the source, settings snapshot, diff, trace or audit
- **AND** the portable settings digest stays unchanged and the existing run history remains intact

#### Scenario: Restore configuration in a linked project
- **WHEN** an editor chooses to restore an earlier setting as a lasting source change
- **THEN** Studio produces a reviewable source proposal and leaves the selected deployment unchanged
- **AND** a direct database publish or mutation cannot substitute a new portable value for a verified one

### Requirement: Preserve project definition identity in snapshots
A verified snapshot SHALL distinguish authored definitions, references, placements and supporting records. A path change alone SHALL preserve logical identity. A change to one placement SHALL preserve unrelated components and prior release membership.

#### Scenario: Change a single approval edge
- **WHEN** a verified GTM candidate changes only the approval policy for the shared response step in the sales workflow
- **THEN** the new snapshot includes that workflow revision, retains the unchanged HR placement and shared implementation, and exposes only permitted relationships
- **AND** rebuilding an empty index reproduces the same component counts without promoting schemas or fixtures to authored definitions

#### Scenario: Move a module between releases
- **WHEN** a registered implementation moves without changing its stable identity
- **THEN** previous snapshots still locate their original source and the new revision points to the new source without an additional logical component

#### Scenario: Separate schema history from GTM rows
- **WHEN** a verified build adds a qualification field or tightens a sandbox policy and an existing run writes a lead
- **THEN** the candidate records the new contract and its consumers while the row write leaves the configuration digest unchanged
- **AND** re-indexing cannot create, copy or erase a lead, assessment, job or report
