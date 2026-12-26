# project-source-review Specification

## Purpose

Protect the transition from independent Studio publication to reviewed Git authority without losing existing history.

## Requirements

### Requirement: Explicit project authority
A linked project SHALL identify its tenant, project, application, repository, subdirectory and protected branch. Git SHALL be the sole durable source of project definitions. Studio SHALL distinguish draft, proposed, merged and deployed states. Runtime storage SHALL preserve drafts, snapshots, history and audit without independently overriding reviewed definitions.

#### Scenario: Adopt an existing application
- **WHEN** the effective database configuration differs from the selected commit
- **THEN** Studio lists authorized differences and blocks cutover until each is reconciled through review or explicitly discarded and the reviewed release matches the selected configuration

#### Scenario: Prevent competing writers
- **WHEN** a linked client attempts direct database publication, direct restore or startup with a conflicting override
- **THEN** the server rejects the change, retains the active release and offers a source review path to authorized editors

#### Scenario: Preserve unlinked behavior
- **WHEN** an existing project has not completed migration
- **THEN** its database publication and opt-in local source sync remain available under current permissions and its releases are not labeled Git-verified

### Requirement: Project declaration authority through migration
A linked installation SHALL derive active component membership from the reviewed project's typed registration and verified build. Reconciliation SHALL preserve historical identities and distinguish operational data from source definitions.

#### Scenario: Migrate a populated GTM installation
- **WHEN** the legacy binding map, current catalog and new typed project disagree on a workflow, table contract or source owner
- **THEN** cutover identifies the authorized differences and waits for reviewed resolution without losing prior runs, business records or drafts
- **AND** changing a generated index or database record alone cannot install a new definition
