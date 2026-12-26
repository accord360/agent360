# release-provenance Specification

## Purpose

Verify reviewed commits, activate complete releases and prove deployment behavior across installations.

## Requirements

### Requirement: Publish reviewed commits
Publication SHALL require an authorized actor, verified review and required checks for the integrated source, a trusted clean build of its exact full commit and an immutable configuration revision derived from that source. The target SHALL verify repository, project, environment, artifact digest and configuration before admitting new runs. Executable changes SHALL pass compilation and tests outside the serving process.

#### Scenario: Merge differs from the review head
- **WHEN** a review is squashed, rebased or merged
- **THEN** publication verifies review coverage of the integrated changes and builds the resulting commit, rejecting any unreviewed additions or artifact built only from a different head

#### Scenario: Publication fails
- **WHEN** approval is withdrawn, required checks fail, the artifact or configuration differs, or another publisher changes the expected active release
- **THEN** activation fails without partial changes, leaves the valid active release serving and records the reason and actor

#### Scenario: Publish settings only
- **WHEN** a reviewed change affects only a prompt or setting
- **THEN** its exact commit and configuration revision are verified through the same release process before any new run observes the change

### Requirement: Portable deployment authority
A self-hosted installation SHALL support the reviewed release lifecycle using customer-operated services without a hosted Agent360 dependency. Agent360 Platform SHALL isolate each tenant's repository grants, build inputs, catalog, release selection, drafts and audit. Both SHALL bind each environment activation to one complete verified artifact and snapshot under a concurrency check with an atomic audit record.

#### Scenario: Promote a reviewed project between environments
- **WHEN** an operator promotes the same verified artifact from staging to production
- **THEN** each environment resolves its own authorized secret references and keeps a separate active pointer, while both identify the same reviewed project specification
- **AND** any incompatible configuration or missing permission leaves the destination unchanged

#### Scenario: Recover after a service interruption
- **WHEN** the repository provider or management service becomes unavailable after activation
- **THEN** the last verified release continues under valid local authority, new unverifiable actions are blocked and recovery reconciles pending operations without duplicate activation

#### Scenario: Reuse a repository across tenants
- **WHEN** separate installations reference the same Git commit
- **THEN** possession of a commit, run ID or artifact digest grants no cross-tenant read, promotion, source write or rollback access

### Requirement: GTM project roundtrip
The GTM fixture SHALL demonstrate equivalent project changes and inspectable releases across local, self-hosted and managed Studio without external message delivery or paid providers.

#### Scenario: Review, pull, execute and revert deployment
- **WHEN** editors change GTM instructions, a bounded setting, a Rust step and a workflow edge through local and remote review paths
- **THEN** equivalent bases produce matching diffs, a clean Git pull reproduces the reviewed files, and the approved build exhibits all four changes on fresh fixture runs with matching release metadata

#### Scenario: Preserve the previous execution
- **WHEN** a pre-change GTM approval resumes after rollout and an operator subsequently rolls back
- **THEN** the approval completes on the prior release, post-rollout records remain attributable to their original build, and a fresh run after rollback exhibits the previous behavior

### Requirement: Verify GTM project composition before activation
Activation SHALL validate the portable project declaration, derived ownership index, typed dependencies and compatible runtime resources against the reviewed build. The optional reporting variant SHALL preserve business data and enforce isolation during promotion and recovery.

#### Scenario: Compare a clean GTM build across deployment modes
- **WHEN** local, self-hosted and managed installations build the same reviewed GTM project
- **THEN** the public components, stable keys, source owners and references agree across the SDK, CLI and Studio for equivalent grants
- **AND** generated schemas and fixtures add no authored components, and default qualification has no reporting side effects

#### Scenario: Activate reporting and recover a job
- **WHEN** an authorized operator promotes the optional workflow with compatible tables and isolation policies and an offline report is interrupted after persistence
- **THEN** the authorized continuation uses the pinned contract and produces one accepted report and one assessment for that operation
- **AND** incompatible resources block activation or rollback without deleting business rows, granting host access or changing the prior serving release
