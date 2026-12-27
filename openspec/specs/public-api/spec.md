# public-api Specification

## Purpose

Give application developers and operators one predictable way to configure,
invoke and inspect Agent360 through Rust, HTTP and the command line.

## Requirements

### Requirement: Discoverable public operations

Agent360 SHALL publish a compatibility inventory mapping public Rust exports,
settings, HTTP routes and CLI commands to a recommended entry point or an
explicit advanced or legacy path. It SHALL identify unsupported operations by
interface and require fewer distinct setup concepts for the common paths.

#### Scenario: Upgrade an existing integration
- **WHEN** a developer looks up a legacy operation
- **THEN** the inventory identifies its supported replacement or retained purpose, required permissions and compatibility tests

#### Scenario: Compare the default surface
- **WHEN** the release review compares the baseline and migrated examples
- **THEN** it reports primary and total surface counts separately and shows a reduction in required setup concepts without hiding removed behavior

### Requirement: Concise HTTP chat with stable contracts

Authenticated chat SHALL accept a text-only request for a new conversation,
return its correlation identifiers and continue to accept explicit event and
thread identifiers. Existing clients SHALL retain response and streaming behavior.

#### Scenario: Start and continue
- **WHEN** an authenticated caller submits only content to a permitted agent
- **THEN** the service allocates a new scoped thread and event and returns identifiers for the thread, event and run so the caller can continue the conversation

#### Scenario: Retry a known event
- **WHEN** a caller reuses an explicit event ID with the same scoped payload
- **THEN** the service returns the existing execution without repeating model or tool effects, and conflicting payloads retain the existing rejection behavior

#### Scenario: Existing integrations
- **WHEN** an existing client sends the original complete chat payload, reconnects to a run event stream or uses a signed Slack callback
- **THEN** existing JSON shapes, event cursor semantics and signature verification remain compatible

### Requirement: Consistent terminal commands

The CLI SHALL group discovery, invocation and run operations by resource,
provide contextual help and support machine-readable results. Legacy commands
SHALL continue to work with their existing arguments and output.

#### Scenario: Scripted run inspection
- **WHEN** a script requests JSON for a grouped run inspection command
- **THEN** standard output contains one parseable result with the run ID and status, diagnostics use standard error and success exits zero

#### Scenario: Incorrect command
- **WHEN** an operator supplies invalid arguments
- **THEN** the command fails with a nonzero exit code and focused usage guidance without invoking a model or mutating a run

### Requirement: Shared run lifecycle and authorization

For supported operations the SDK, HTTP and CLI SHALL agree on the meaning of
run status, approvals, cancellation, event history, child inspection and retry.
Simplification SHALL preserve existing caller, reviewer and operator boundaries.

#### Scenario: Inspect after cancellation
- **WHEN** an authorized caller requests cancellation of a running workflow
- **THEN** the result distinguishes a cancellation request from a terminal state and supported inspection paths report the same persisted outcome

#### Scenario: Restricted operations
- **WHEN** an unauthorized principal requests another caller’s run, an approval or a failed-child retry
- **THEN** the operation discloses no private run details and causes no state transition

### Requirement: Shared configuration and diagnostics

Public interfaces SHALL distinguish validation, authentication, permission,
missing resource, state conflict, deadline, cancellation and upstream failures.
Diagnostics SHALL support correlation without exposing secrets or prompt bodies.

#### Scenario: Correct a setup error
- **WHEN** startup encounters an invalid setting or missing credential
- **THEN** it identifies the setting and corrective action before listening or scheduling work and omits secret values

#### Scenario: Match failures across clients
- **WHEN** equivalent calls fail for the same reason
- **THEN** the documented mapping relates the SDK error, HTTP status and CLI failure category, preserving existing wire contracts and safe run identifiers

### Requirement: Versioned command transport
The system SHALL negotiate API versions and expose typed errors, scoped pagination and idempotent mutation keys.

#### Scenario: A caller reuses a mutation key with different content
- **WHEN** a caller reuses a mutation key with different content
- **THEN** the API returns conflict without applying a second command

### Requirement: Remote client consistency
The system SHALL preserve run identity, cancellation, cursor gaps and authorization errors across Rust and TypeScript remote clients.

#### Scenario: A remote cursor predates retained history
- **WHEN** a remote cursor predates retained history
- **THEN** both clients surface the gap without submitting another turn

### Requirement: Machine-readable command results
The system SHALL offer stable JSON and documented exit codes for discovery, run control and inspection.

#### Scenario: A scripted inspection is denied
- **WHEN** a scripted inspection is denied
- **THEN** the process exits nonzero with the SDK error code and no protected details

### Requirement: Host the same project with explicit capabilities
The SDK SHALL support a default server and optional supplied host over the same verified project, typed server policy and route contracts. Before serving, each host SHALL reject unsupported required capabilities, invalid limits or origins, conflicting routes, insecure exposure and missing identity policy. Custom endpoints SHALL be protected by default and unable to shadow reserved operations.

#### Scenario: Exercise equivalent hosts
- **WHEN** a project exposes a protected typed custom operation alongside standard chat, streaming and run endpoints on both hosts
- **THEN** both apply equivalent authorization, request and response validation, size limits, routing, cancellation, diagnostics and safe error behavior
- **AND** neither the public listener nor a custom route exposes private Studio administration, including when a Studio login succeeds

#### Scenario: Fail closed when mounting
- **WHEN** a host lacks a required hook, trust boundary, streaming or cancellation capability, declares an invalid policy or mounts a conflicting method and path after prefix normalization
- **THEN** initialization identifies the problem before exposing partial routes or starting background jobs and never silently disables protection

### Requirement: Isolate middleware and verified request context
The SDK SHALL allow ordered before and after processing and early rejection for standard and custom routes. Only the trusted verifier SHALL establish identity. Request extensions SHALL be bounded, validated and isolated from credentials, grants, run identity and other requests. Completion hooks SHALL run exactly once for entered layers on every terminal outcome.

#### Scenario: Short circuit and unwind
- **WHEN** two ordered layers enter a request and the inner one rejects it
- **THEN** downstream handlers and effects never run, entered layers finish in reverse order and one safe outcome is observed
- **AND** normal completion, handler error, timeout, stream cancellation and disconnect also finish once without rewriting a committed response

#### Scenario: Resist untrusted context
- **WHEN** simultaneous users send conflicting project, role, subject or trace assertions through headers, body, Studio test fields or custom middleware
- **THEN** only validated nonprivileged request values reach that request, forged authority fails and neither actor nor grants leak into the other request or a subsequent retry
- **AND** nested operations retain the authorized principal, pinned project, limits and lineage and Slack verification remains bound to the original request bytes
