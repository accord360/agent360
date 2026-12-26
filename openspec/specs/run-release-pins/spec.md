# run-release-pins Specification

## Purpose

A pending approval survives promotion and rollback with the original executable, settings and current authorization.

## Requirements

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

### Requirement: Resolve historical component usage
A recorded invocation SHALL identify the verified project revision and the exact definition and placement used where applicable. Inspection SHALL resolve those records under current authorization independently of the selected checkout.

#### Scenario: Inspect a moved or retired GTM step
- **WHEN** a pending GTM approval resumes after the step implementation moves or its registration is retired in a later release
- **THEN** the old execution identifies its original workflow, node, agent target and step revision and any authorized link resolves against that original commit
- **AND** the HR placement stays distinct and missing evidence yields an explicit unknown or blocked state without substitution from the current checkout

#### Scenario: Resume reporting after a schema rollout
- **WHEN** a report pauses after persisting a qualification and a newer release changes the schema or sandbox limits
- **THEN** the original operation retains its verified contract and receipt and resumes only with compatible authorized resources
- **AND** an incompatible binding or revoked grant blocks the job without inserting another qualification or restoring expired access
