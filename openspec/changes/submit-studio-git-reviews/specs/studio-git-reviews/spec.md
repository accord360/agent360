# Spec Delta

## Purpose

Local and remote edits yield equivalent files. Retrying a lost response creates no second review or commit.

## ADDED Requirements

### Requirement: Equivalent remote project edits
Studio SHALL produce the same project-relative changes for the same authorized edits against the same base across deployment modes. Rust owns executable step logic and workflow topology. Prompts and portable typed settings SHALL use project-declared source files. Draft save alone SHALL have no source or runtime effects. Remote writes SHALL use the verified review destination and reconcile retries.

#### Scenario: Review a remote change
- **WHEN** an authorized self-hosted or managed editor submits a proposal
- **THEN** the service writes only the confirmed changes to a scoped review branch, opens or updates a review against the protected destination, and returns its identity and full commit without changing production

#### Scenario: Pull and return changes
- **WHEN** a developer pulls the merged review into a clean checkout and later merges an independently reviewed code change
- **THEN** ordinary Git supplies all project changes without a database export and Studio can refresh to the new source while identifying the separately deployed revision

#### Scenario: Interrupted remote submission
- **WHEN** the branch write succeeds but the review response is lost
- **THEN** retry reconciles the existing proposal without duplicate commits, duplicate reviews, force pushes or activation

### Requirement: Remote review authorization
The server SHALL enforce installation-scoped grants on every submission and SHALL confirm authenticated provider events against the current authorized review head.

#### Scenario: Replay an outdated review event
- **WHEN** a duplicate or late approval arrives after the review head changes or access is revoked
- **THEN** the previous approval cannot authorize the new tree and the service neither resubmits changes nor activates a release

#### Scenario: Submit through a customer provider
- **WHEN** an authorized installation advertises the optional review extension for a customer-supplied repository provider
- **THEN** Studio uses the bound repository and project to submit the reviewed diff through the same controls as a built-in provider
- **AND** removal of the capability blocks submission without bypassing review
