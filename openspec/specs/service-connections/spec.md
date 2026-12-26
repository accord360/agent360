# service-connections Specification

## Purpose

Enable the application to resolve renewable service grants through opaque handles and check revocation at use.

## Requirements

### Requirement: Scoped credential leases
The system SHALL resolve renewable service grants through opaque handles and check revocation at use.

#### Scenario: An OAuth grant is revoked after a lease is issued
- **WHEN** an OAuth grant is revoked after a lease is issued
- **THEN** the adapter refuses the request and no credential enters model context or logs

### Requirement: Resolve personal grants without changing connection policy
A user-mode run SHALL resolve personal dependencies against the verified initiating user's grants and separately validate any explicitly approved shared operation. Missing recoverable personal access SHALL suspend the protected operation. Policy denial, revocation and missing credentials SHALL never cause account, source or subject fallback.

#### Scenario: Already connected
- **WHEN** a verified user has the necessary scoped grants for a calendar agent
- **THEN** the run continues without prompting and all personal paths use only that user's resolved grants

#### Scenario: Server connected but app missing
- **WHEN** a scheduling skill can authenticate its MCP server but its Google Calendar operation also requires Calendar and Sheets and Calendar access is missing
- **THEN** the workflow pauses before sending the protected request and asks only for the missing access in the originating private context
- **AND** it never borrows a server operator's account or presents per-node choices

#### Scenario: Ambiguous account
- **WHEN** several accounts exist without a unique approved user selection
- **THEN** the original user must resolve ambiguity through their own account setup at the root before execution and no nested override is accepted

#### Scenario: Recover only the personal part
- **WHEN** a verified user has a permitted shared company lookup but lacks a required personal Calendar connection
- **THEN** only that user's Calendar authorization is requested privately at the origin and only the matching user connection is updated
- **AND** the original request continues once after all checks pass without re-running completed work

#### Scenario: Refuse a substitute
- **WHEN** the shared connection is revoked during personal authorization or access to a required resource is denied
- **THEN** the affected operation remains blocked with a safe reason, no credential substitution and no user prompt to repair a shared connection

### Requirement: Bind Connect to the original request
The system SHALL present a private Connect action in the originating Slack or web context for the authorized user and identify the service, reason and minimum permissions. The action SHALL require verified origin and callback identity, bounded lifetime and single use. No provider secret or credential SHALL reach chat, model context, project source, telemetry or run history.

#### Scenario: Connect from Slack
- **WHEN** a verified Slack participant opens their Connect action and grants the missing service
- **THEN** a verified callback for that pending user, application and resource stores only the scoped grant through the trusted credential service
- **AND** the workflow continues in the original conversation without resubmitting the request

#### Scenario: Reject a mismatched response
- **WHEN** a different principal opens a copied link, a signed request is stale or the callback has the wrong tenant, state, issuer, audience, redirect or scopes
- **THEN** authorization cannot attach to the run, no privileged data is disclosed and no progress is made

#### Scenario: No safe return route
- **WHEN** the origin cannot privately deliver a verified action
- **THEN** the run remains visibly blocked or ends with a safe reason and no link is sent to another channel

### Requirement: Resume a pending user run once
Authorization SHALL resume only the original pinned run and pending operation after revalidating identity, path, all required grants and current policy. Duplicate events and worker restarts SHALL NOT duplicate progress or effects.

#### Scenario: Concurrent completion
- **WHEN** a web request needs two grants and callbacks arrive out of order and twice across worker restart
- **THEN** the first valid completion does not release the blocked operation until both grants are valid
- **AND** one continuation resumes the original checkpoint and prior effects are not repeated

#### Scenario: Cancel or expire
- **WHEN** authorization is denied, cancelled, expires or the run stops before callback
- **THEN** the user sees a safe outcome, obsolete actions are invalid and late callbacks cannot resume a terminal run

#### Scenario: Revoke during suspension
- **WHEN** a previously resolved personal grant is revoked while waiting on another dependency
- **THEN** the operation remains blocked, requires valid reauthorization for the same authorized account or stops safely
- **AND** a system-mode run cannot enter the interactive flow or acquire user access
