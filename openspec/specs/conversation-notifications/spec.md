# conversation-notifications Specification

## Purpose

Allow triggered workflows to deliver proactive notifications into existing or new recipient conversations with durable, independently inspectable child outcomes.

## Requirements

### Requirement: Explicit authorized notification destinations
Notification batches SHALL use explicit canonical recipients and either an existing owned conversation or a new conversation intent. The application MUST validate all recipients, installation links, agent policies and sender authorization before delivery admission. Missing or ambiguous destinations MUST fail closed.

#### Scenario: Invalid second recipient
- **WHEN** an otherwise valid batch contains an unlinked or wrongly scoped recipient
- **THEN** the batch is rejected before any notification sends

### Requirement: Real Slack notifications through shared delivery
The configured Slack adapter SHALL deliver existing destinations as mapped thread replies and new destinations as new bot DM root messages. It MUST persist stable receipts and bind destination/content to the logical send identity. Rate limits, rejections and uncertain effects MUST retain their classifications and reconciliation requirements.

#### Scenario: Confirmed send followed by restart
- **WHEN** Slack confirms a send but the application history checkpoint is interrupted
- **THEN** recovery reuses the receipt and commits local history without another Slack post

#### Scenario: Ambiguous Slack result
- **WHEN** the adapter cannot confirm whether Slack accepted the request
- **THEN** it records uncertainty and blocks resend pending explicit reconciliation

### Requirement: Triggered notification acceptance
A bounded notification workflow SHALL be runnable from an authenticated authorized webhook and from simulated cron fixtures, with one inspectable child per destination. Live testing MUST address only explicitly confirmed linked recipients and MUST NOT enable a recurring live schedule.

#### Scenario: Mixed conversation batch
- **WHEN** an authorized webhook supplies existing and new conversation destinations
- **THEN** the parent and linked delivery children persist their outcomes and conversation references

### Requirement: Scoped durable signals
The system SHALL bind each signal to an authorized target and deduplicate by source, target and signal identity.

#### Scenario: A sender retries after losing an acknowledgement across restart
- **WHEN** a sender retries after losing an acknowledgement across restart
- **THEN** one inbox item exists and the retry receives its original acknowledgement
