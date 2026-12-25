# outbound-delivery Specification

## Purpose

Define transport-independent outbound delivery so workflows can address explicit
recipients and recover sends without coupling execution to a messaging provider.

## Requirements

### Requirement: Registered outbound delivery
Applications SHALL register named delivery sinks through shared contracts. Each send MUST specify its recipient and content. Transport authentication and protocol handling MUST remain inside adapters, and a recipient MUST NOT implicitly become the execution principal.

#### Scenario: Scheduled service sends to an explicit recipient
- **WHEN** a scheduler-owned child invokes a registered sink with a fixture recipient
- **THEN** delivery addresses that recipient while retaining the scheduler execution identity

#### Scenario: Unknown sink or missing recipient
- **WHEN** a delivery references an unregistered sink or an empty recipient
- **THEN** validation rejects the request before any send occurs

### Requirement: Stable delivery identity
Each logical delivery SHALL retain one idempotency identity across attempts. Matching repeated requests SHALL return the recorded receipt when the sink supports durable deduplication. Reusing an identity with different content or recipient MUST be rejected.

#### Scenario: Retry after capture before checkpoint
- **WHEN** the fixture sink captured a delivery but its workflow checkpoint was interrupted
- **THEN** recovery returns the original receipt without capturing a second delivery

#### Scenario: Conflicting key reuse
- **WHEN** a recorded delivery identity is reused with a different recipient or content
- **THEN** the sink rejects the conflict without sending the changed request

### Requirement: Classified delivery failures
Delivery SHALL distinguish known retryable failure, permanent rejection and uncertain effect. Explicit retries MUST respect retry-after bounds. An uncertain send MUST require reconciliation before another attempt; cancellation MUST preserve any recorded completed effect.

#### Scenario: Known safe retry
- **WHEN** a send fails before any effect with a retryable classification
- **THEN** an authorized explicit retry can attempt it again after any retry-after bound

#### Scenario: Uncertain external effect
- **WHEN** delivery cannot determine whether the recipient received the content
- **THEN** recovery records uncertainty and blocks blind resend until reconciled

#### Scenario: Permanent rejection
- **WHEN** a sink permanently rejects a recipient
- **THEN** the child records the rejection and automatic recovery does not resend it

### Requirement: Offline delivery fixture
The harness SHALL provide a durable fixture sink with inspectable receipts and scripted safe failures. The digest fixture MUST use explicit test recipients, require no model credentials and perform no external delivery.

#### Scenario: Fixture digest execution
- **WHEN** the local digest fixture runs for three seeded recipients
- **THEN** it captures only local receipts and makes no Slack, email or model requests

### Requirement: Origin-bound channel adapters
The system SHALL validate ingress authenticity and bind reply receipts to connection, thread and delivery key across retries.

#### Scenario: A signed inbound event is retried after a receipt commits
- **WHEN** a signed inbound event is retried after a receipt commits
- **THEN** the original receipt is reused without sending another reply

#### Scenario: Origin-bound channel adapters succeeds
- **WHEN** a verified user requests an authorized delegated action in a thread
- **THEN** the approved result returns once to that thread with a correlated receipt
