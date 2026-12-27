# Spec Delta

## ADDED Requirements

### Requirement: Select named observability in the project
The project SHALL explicitly select its named typed Observability configuration. Its source SHALL own enablement, signal choices, sampling, safe redaction and bounded export settings. The SDK SHALL initialize and stop the pipeline on both hosts without manual project hooks. Credentials SHALL remain outside the declaration and inspection data.

#### Scenario: Trace nested execution and recovery
- **WHEN** a selected configuration traces an agent invoking a workflow and tool, then retrying or resuming
- **THEN** authorized Studio users see correlated spans and logs with root identity and distinct attempts, bounded aggregate metrics remain accurate under sampling and no previously completed effect is replayed
- **AND** untrusted callers cannot view another project's diagnostics, set privileged context or expose bodies and secrets

#### Scenario: Validate and disable the configuration
- **WHEN** two configurations compete, sampling is invalid or an unsafe exporter is requested
- **THEN** startup fails safely before accepting work
- **AND** disabled collection starts no exporters, required redaction cannot be weakened and shutdown leaves host-owned resources intact

### Requirement: Configure diagnostics once across hosts
The SDK SHALL expose typed optional tracing, logs and metrics settings shared by default and supplied hosts. Lifecycle management SHALL avoid duplicate subscribers and exports, respect host ownership, preserve scoped Studio evidence and keep telemetry overhead and shutdown bounded. No exporter or personal data collection SHALL be implicitly enabled by project selection.

#### Scenario: Compare telemetry across hosts
- **WHEN** an operator enables telemetry and exercises successful, rejected, failed and cancelled requests through each host
- **THEN** each request produces one terminal outcome, safe correlated logs and spans according to sampling policy, and bounded count and duration measures without credential, payload or identity labels
- **AND** accepted runs link to their authorized trace, while rejected requests create no fictitious runs and host-owned subscribers remain usable after shutdown

#### Scenario: Disable or interrupt export
- **WHEN** export is disabled, a configured destination goes offline or a full queue encounters shutdown
- **THEN** calls retain their application outcome, diagnostics indicate loss safely, draining ends within the configured deadline and absent evidence stays distinguishable from a zero count
- **AND** invalid options are reported without revealing credentials before the host starts and the runtime remains usable without an exporter
