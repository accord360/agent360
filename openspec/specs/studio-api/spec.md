# studio-api Specification

## Purpose

Serve the Studio browser application and its project-scoped API from one origin while keeping administrative credentials, execution and source authority off the client.

## Requirements

### Requirement: One Studio origin
Studio SHALL serve its built user interface, typed API under `/api/studio/v1`, event streams and registered authentication callbacks from the same origin without a JavaScript server or intermediary. Existing Studio navigation URLs SHALL remain usable.

#### Scenario: Open a bookmarked workflow
- **WHEN** a developer reloads a triggered workflow graph URL on a deployment with no server-side JavaScript runtime
- **THEN** the UI loads the same route and query, authenticates as needed and calls the Studio API directly

#### Scenario: Distinguish API and browser navigation
- **WHEN** a browser requests an unknown API operation, a missing asset or an invalid callback
- **THEN** Studio returns a scoped error and never substitutes an HTML application shell for those requests

### Requirement: Project-specific server sessions
Studio SHALL bind each opaque browser session to an authenticated operator, authorized project, environment, trusted destination and expiry. It SHALL keep upstream credentials server-side, protect cookies from client scripts, check mutation origins and reject invalid sessions before forwarding requests.

#### Scenario: Switch from one project to another
- **WHEN** the operator selects a second running project
- **THEN** Studio requests authentication for that project and clears the former session's cached data, active streams and pending confirmations
- **AND** the former project's token cannot authorize requests for the destination

#### Scenario: Reject cross-origin changes and replay
- **WHEN** an untrusted origin issues a mutation or a client retries after disconnect, expiry, revoked access or a changed project binding
- **THEN** the operation fails without upstream effects, disclosure of private data or automatic fallback to another project

#### Scenario: Complete repository authorization
- **WHEN** a provider redirects back from an approved connection flow
- **THEN** Studio verifies the pending state, session, project and return destination once, keeping provider credentials out of browser responses and logs
- **AND** a repeated or mismatched callback fails without creating a connection

### Requirement: Preserve authorized Studio operations
Studio SHALL support catalog and component editing, source review, agent surfaces, Playground, workflows, tests, evals, runs and traces through explicit operations. The harness SHALL remain authoritative for permissions, storage, execution and publication. Studio SHALL reject caller-supplied upstream addresses, arbitrary paths, forwarded credentials and unsupported operations.

#### Scenario: Inspect a run from the selected project
- **WHEN** an authenticated developer filters runs and opens an authorized execution
- **THEN** the result preserves the project, filters, pagination, graph or agent loop evidence and existing redactions

#### Scenario: Retain a sensitive operation's safeguards
- **WHEN** a user previews a source change, tests a connection or opens Playground
- **THEN** the operation does not implicitly apply files, publish, send a Slack message or authorize a chargeable inference
- **AND** privileged submissions require their existing permissions and confirmations without exposing credentials

#### Scenario: Upstream unavailable
- **WHEN** a harness or connector times out or returns invalid data
- **THEN** the client receives a bounded error with a correlation identifier and no raw headers, tokens, filesystem contents or upstream body
- **AND** Studio never replays a mutation automatically

### Requirement: Bound streaming lifetimes
Studio SHALL deliver authorized test and execution events incrementally, preserve supported ordering and resume behavior, and release upstream resources on disconnect, revoked access, timeout or shutdown.

#### Scenario: Watch and leave a test
- **WHEN** the first event arrives before a test finishes and the browser later closes the stream
- **THEN** the browser receives the event before completion and the abandoned subscription closes without implicitly cancelling the underlying run
