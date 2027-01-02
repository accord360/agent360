# platform-observability Specification

## Purpose

Provide useful structured execution telemetry without exporting message content or sensitive identity, using one shared naming vocabulary.

## Requirements

### Requirement: Centralized optional telemetry
Implemented workflow, run, step, checkpoint, approval and dispatch paths SHALL emit structured outcomes, counts and durations through caller-installed tracing and optional metrics sinks. All names and keys SHALL be defined in core telemetry.rs.

#### Scenario: Representative run signal
- **WHEN** a workflow executes and checkpoints a step
- **THEN** a caller-installed observer receives linked workflow/step signals and operation counts/durations with no prompt, argument, credential or raw caller-ID payload

### Requirement: End-to-end trace continuity
A supported trigger flow SHALL retain one valid trace ID through dispatch, workflow, parallel branches and component tasks. Resume SHALL load propagation context separately from checkpoint/user payload and start a new child span. Independent flows SHALL get fresh IDs and metrics SHALL exclude trace IDs.

#### Scenario: Resume trace
- **WHEN** an approved workflow resumes after reopening execution storage
- **THEN** its resumed step has the same trace ID and a new span ID, while no span remains live across the pause

#### Scenario: Untrusted context
- **WHEN** ingress has no valid trusted W3C traceparent
- **THEN** a new trace context is generated rather than trusting caller payload identity

### Requirement: Scoped run and trace exploration
The server SHALL offer authorized run search and correlated span retrieval using the same contract across deployments. Studio SHALL distinguish workflow events from recorded spans, preserve trace continuity through resume and support bounded local collection. Trace records SHALL exclude secrets and raw payloads.

#### Scenario: Trace a local test
- **WHEN** a developer runs an agent with a tool in the playground with tracing enabled
- **THEN** Studio opens the recorded run, shows nested operations with timing and outcome, and links the pinned configuration revision

#### Scenario: Missing telemetry
- **WHEN** trace recording is disabled, unavailable or expired
- **THEN** the run and recorded workflow events remain inspectable with an explicit indication of unavailable spans

#### Scenario: Denied trace
- **WHEN** a caller supplies a run or trace ID from another project
- **THEN** neither the search results nor the trace endpoint reveal that project's data

### Requirement: One OpenTelemetry trace per triggered execution
The shared execution boundary SHALL allocate one distinct trace per accepted user message or independently triggered root run across all registered triggers. It SHALL retain the trace ID across internal work and durable continuation and SHALL link trusted upstream context without merging independent runs.

#### Scenario: Two messages in the same conversation
- **WHEN** a user sends two distinct messages in one thread with the same incoming trace context
- **THEN** each message has a separate trace containing its own dispatch, workflow and component spans

#### Scenario: Retry and resume
- **WHEN** an event is redelivered concurrently, a child retries and an approval resumes after restart
- **THEN** the original run retains one trace ID, no additional root execution is created and resumed spans use fresh span IDs

#### Scenario: Webhooks and scheduled work
- **WHEN** two distinct webhook events and two independent scheduled runs execute during one scheduler interval
- **THEN** four distinct traces are recorded and each root's fan-out work remains in its own trace

### Requirement: Correlated OpenTelemetry logs and metrics
Every triggered execution SHALL produce structured lifecycle logs with run and trace correlation and contribute to bounded OpenTelemetry metrics. The host SHALL support optional OTLP export for all three signals without requiring an external service. Studio SHALL support authorized log and trace correlation and aggregate metrics.

#### Scenario: Failed tool call
- **WHEN** a triggered run fails after a tool retry
- **THEN** logs identify the run and relevant spans, metrics distinguish retries from the single terminal failure and no raw payloads or high-cardinality metric labels are exported

#### Scenario: Collector outage
- **WHEN** the configured OTLP collector is unavailable
- **THEN** execution continues, telemetry queues remain bounded and delivery loss is observable

### Requirement: Public SDK telemetry constants
The SDK SHALL expose every supported public Agent360 span name, event name, instrument name, unit, attribute key, resource key, bounded label, outcome, trigger kind, surface kind and propagation header through agent360_sdk::telemetry. SDK constants, exported signals and Studio queries SHALL share canonical definitions and existing public wire spellings. Run and trace identifiers SHALL be excluded from the metric label namespace.

#### Scenario: Instrument a custom tool
- **WHEN** a developer imports operation, attribute, metric, label and outcome constants through the SDK alone
- **THEN** their instrumentation can use the same names and values as the built-in tool path without hard-coded telemetry strings or direct core imports

#### Scenario: Prevent vocabulary drift
- **WHEN** a new public telemetry field or instrument is emitted
- **THEN** a contract test verifies its SDK constant, documentation, permitted signal types and generated Studio catalog entry

### Requirement: Diagnostic outcome correlation
The system SHALL attach authorized stage, duration, reason and fallback evidence to evaluation cases separately from workflow status and mark unavailable evidence explicitly.

#### Scenario: A successful turn uses fallback during exporter outage
- **WHEN** a successful turn uses fallback during exporter outage
- **THEN** the evaluation retains the workflow result and marks absent trace evidence unavailable without inferring normal behavior

### Requirement: Distinguishable diagnostic outcomes
The harness SHALL correlate safe HTTP, Slack, dispatch, queue, runtime, policy, model, tool, storage, retry and delivery signals and expose bounded reason counts and latency.
#### Scenario: Guarded reply
- **WHEN** a guard substitutes a response
- **THEN** the model turn may succeed while a correlated policy fallback records a fixed reason
#### Scenario: Unsupported provider response
- **WHEN** Gemini returns unsupported parts or a nonstandard finish
- **THEN** diagnostics distinguish the cause without emitting remote content

### Requirement: Authorized run triage
Studio SHALL show authorized run timing, source, status, diagnostic stage and reason when known, filter issues and render correlated span timing.
#### Scenario: Expired trace
- **WHEN** trace recording was disabled or spans expired
- **THEN** Studio retains known workflow information and identifies missing telemetry without inventing values

#### Scenario: Restart GTM Compose
- **WHEN** a GTM harness restarts with its private trace volume
- **THEN** Studio can inspect retained spans up to the configured bound and displays older checkpoint attempts separately, without a Playground panel

### Requirement: Private telemetry services
Both Compose profiles SHALL send OTLP to private VictoriaLogs, VictoriaTraces and VictoriaMetrics with bounded retention. Only authorized server-side queries may enrich Studio.
#### Scenario: Degraded services
- **WHEN** a store cannot answer within budget
- **THEN** Studio identifies the missing data and continues to display authorized workflow history

### Requirement: Separate service and run diagnostics
Studio SHALL use authenticated file routes and keep service-wide VictoriaMetrics queries on Dashboard.
#### Scenario: Direct run link
- **WHEN** an operator opens a run URL
- **THEN** the view shows only its trace, attempts, logs and events and does not query service metrics
#### Scenario: Invalid link
- **WHEN** an operator requests an unmatched path
- **THEN** Studio responds with HTTP 404 and a Dashboard link

### Requirement: Grounded example recovery
The GTM example SHALL require confirmed company, seats and monthly USD budget, and route any recovered qualification through normal tool checks.
#### Scenario: Labelled response
- **WHEN** the user supplies the company, seats and USD budget in response to a monthly budget question
- **THEN** the authorized tool can assess those values once without accepting malformed provider arguments

#### Scenario: Acknowledging the recommended next step
- **WHEN** a private GTM conversation accepts a verified assessment’s next step
- **THEN** the reply uses the recorded tool exchange once without repeating the call or quoting an unverified amount, and the policy outcome is observable
- **AND** corrections, failed turns, different callers and different threads prevent reuse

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

### Requirement: Find authorized runs and conversations
Studio SHALL display a full-width runs list with search, status, source and time filters, stable sorting, refresh, reset and pagination. Conversation search SHALL respect existing caller and application boundaries without exposing message text in run summaries, telemetry or URLs.

#### Scenario: Find a conversation across pages
- **WHEN** an authorized operator searches by conversation ID or permitted message text, narrows the results and chooses an order
- **THEN** the page contains only eligible matching runs ordered before pagination, with the selected controls preserved on return from a run

#### Scenario: Restricted data
- **WHEN** a caller lacks trace access or searches another caller's messages
- **THEN** the request cannot disclose restricted runs, messages or matches

### Requirement: Inspect one run without a second sidebar
Opening a run URL SHALL show only that run in the Studio content area, with its identifiers, status, timing, diagnostics, execution, version and event evidence when available. It SHALL provide a way back to the list without requesting unrelated runs for the detail view.

#### Scenario: Open a direct link
- **WHEN** a developer opens or refreshes a run link
- **THEN** the selected detail loads independently of list data and the global Studio navigation remains available without another run list or empty selection pane

### Requirement: Chronological run observability
Studio SHALL show the selected trace's retained logs and spans together in ascending event time, provide individual log and trace inspection and distinguish measured run activity from time-aligned service-wide metrics. It SHALL retain the authorized trace boundary and distinguish unavailable data from empty results.

#### Scenario: Inspect mixed signals
- **WHEN** spans and logs arrive in different orders from the harness and Victoria stores
- **THEN** the timeline interleaves span starts and log timestamps in chronological order, keeps ties deterministic, places unknown times last and identifies related spans

#### Scenario: Compare measurements during a partial outage
- **WHEN** one store is unavailable or has no records
- **THEN** remaining signals and workflow events stay usable, missing data is explained and service metrics are never represented as attributable to the selected run
