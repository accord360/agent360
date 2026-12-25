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
