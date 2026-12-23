# Spec Delta

## Purpose

Make every execution explainable from its effective release and prevent unreviewed or mismatched project changes from reaching linked environments.

## ADDED Requirements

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

### Requirement: Immutable execution identity
Each new linked run SHALL record a scoped immutable release ID, stable repository identity and project path, full commit object ID, artifact digest, configuration revision and build state at admission. Authorized API, CLI and Studio inspection SHALL expose that identity after restart. Traces SHALL correlate to the same record without embedding source or secrets.

#### Scenario: Resume or retry across a rollout
- **WHEN** a run starts on release A and release B becomes active before approval, retry, child execution or recovery
- **THEN** the original execution and descendants retain A and its configuration under current authorization, independent new runs use B, and missing A blocks incompatible continuation

#### Scenario: Local development and legacy records
- **WHEN** a developer runs a build with staged, unstaged or relevant untracked changes, or opens a record lacking build evidence
- **THEN** inspection identifies dirty or unknown state, displays known build-time facts including the base commit when available, never invents missing values and disallows promotion as a verified release

#### Scenario: Checkout moves after build
- **WHEN** the working tree changes after a binary is built
- **THEN** the recorded execution identifies the binary and configuration actually used and reports checkout divergence separately

### Requirement: Drift and reversible activation
The system SHALL distinguish source advancing ahead of deployment from runtime drift. It SHALL prevent mismatched instances from receiving new work and support authorized, audited reactivation of a retained verified release without rewriting Git or prior run history.

#### Scenario: Detect divergence
- **WHEN** the branch advances while the deployed artifact and configuration remain valid
- **THEN** Studio shows pending source changes without automatic deployment, while a mismatched running artifact or configuration fails readiness for new work

#### Scenario: Roll back
- **WHEN** an operator rolls back B to compatible reviewed A
- **THEN** a new audited activation restores A's complete artifact and configuration for new runs, preserves B's run identities and leaves the branch unchanged

#### Scenario: Reject unsafe rollback
- **WHEN** the prior artifact is unavailable, revoked, incompatible with current storage or belongs to a different tenant
- **THEN** rollback fails without altering the active release or disclosing protected metadata

### Requirement: GTM project roundtrip
The GTM fixture SHALL demonstrate equivalent project changes and inspectable releases across local, self-hosted and managed Studio without external message delivery or paid providers.

#### Scenario: Review, pull, execute and revert deployment
- **WHEN** editors change GTM instructions, a bounded setting, a Rust step and a workflow edge through local and remote review paths
- **THEN** equivalent bases produce matching diffs, a clean Git pull reproduces the reviewed files, and the approved build exhibits all four changes on fresh fixture runs with matching release metadata

#### Scenario: Preserve the previous execution
- **WHEN** a pre-change GTM approval resumes after rollout and an operator subsequently rolls back
- **THEN** the approval completes on the prior release, post-rollout records remain attributable to their original build, and a fresh run after rollback exhibits the previous behavior
