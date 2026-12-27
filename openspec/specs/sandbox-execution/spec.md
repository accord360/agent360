# sandbox-execution Specification

## Purpose

Enable the application to enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs.

## Requirements

### Requirement: Bounded isolated jobs
The system SHALL enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs.

#### Scenario: One job exceeds its deadline while a sibling remains active
- **WHEN** one job exceeds its deadline while a sibling remains active
- **THEN** only the offending job and its descendants terminate

### Requirement: Select an execution provider by capability
A named Sandbox SHALL declare a backend, required protections, limits, allowed commands, workspace reference and file visibility. Providers SHALL advertise enforceable capabilities at assembly and prove their availability at launch. Custom providers and SDK implementations SHALL follow the same public contract and grant checks.

#### Scenario: Use the built-in LocalSandbox
- **WHEN** a trusted single-operator development host explicitly enables LocalSandbox and approves a named executable and argument policy for a consumer
- **THEN** it can start that command in a fresh controlled working directory with a minimal environment, bounded input, output, elapsed time and process lifetime
- **AND** registration alone starts nothing and the developer sees that the child has host process permissions

#### Scenario: Refuse an inadequate provider
- **WHEN** untrusted input would select arbitrary commands, a shared managed worker requests LocalSandbox, or policy requires isolation, egress denial or resource containment that the adapter cannot enforce
- **THEN** the host rejects launch without invoking a process, inheriting application secrets or silently substituting a weaker provider

#### Scenario: Extend without special treatment
- **WHEN** a custom adapter supplies the requested capabilities, then loses one between configuration and dispatch
- **THEN** it passes the same selection and negative conformance tests as a built-in and dispatch refuses the stale capability

### Requirement: Make file visibility explicit
Sandbox commands SHALL see workspace data only through an approved shared view or explicit staging bridge. A tool-only mount SHALL never be implicitly bound to a command. Local execution SHALL disclose that a working directory and a staged copy cannot confine native code.

#### Scenario: Verify a shared view
- **WHEN** an isolated adapter and a mounted backend prove the same view, scope, revision and permissions
- **THEN** an authorized command reads the same bytes as the file tool and cannot mutate a read-only shared mount
- **AND** a matching path string without that proof fails before execution

#### Scenario: Bridge selected inputs and outputs
- **WHEN** a consumer stages selected inputs and produces candidate outputs in private scratch space
- **THEN** only permitted revisions are copied, outputs are validated against declared paths, kinds, quotas and permissions and persistent changes require fresh reviewed application or a separately authorized artifact sink
- **AND** unexpected links, partial failures, cancellation, source drift and lost approval never cause an automatic sync back

### Requirement: Manage scoped command lifetimes
Launch, stream, inspect, signal and close SHALL require current ownership. Cancellation, deadlines, revocation and interruption SHALL stop or quarantine affected work. Recovery SHALL reconcile receipts before repeating a potentially effectful invocation.

#### Scenario: Stop only one job
- **WHEN** concurrent commands run and one floods output, expires, is cancelled or loses its grant
- **THEN** its output stays bounded, the owned process tree is stopped and reaped or flagged for cleanup, and unrelated jobs keep running
- **AND** repeated close is safe and terminal evidence includes the reason without leaking payloads

#### Scenario: Lose the completion acknowledgment
- **WHEN** a worker restarts after executing a command but before confirming the result
- **THEN** an authenticated durable receipt recovers that result once, or an uncertain outcome requires reconciliation without a second launch

### Requirement: Preserve isolated report rendering
The existing optional GTM report SHALL retain its reviewed schemas, protected input, bounded output, isolated renderer, idempotency and historical references when migrated to named workspace and execution contracts.

#### Scenario: Render one qualification
- **WHEN** the explicitly enabled workflow persists a qualification and resumes after a lost acknowledgment
- **THEN** it restores one assessment and one scoped report, and only the render step has execution rights
- **AND** missing isolation blocks execution without host fallback, while normal GTM and HR conversations allocate no report workspace or Sandbox
