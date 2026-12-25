## ADDED Requirements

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
