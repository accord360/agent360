# Spec Delta

## ADDED Requirements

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
