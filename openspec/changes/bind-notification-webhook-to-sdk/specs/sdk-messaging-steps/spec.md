# Spec Delta

## MODIFIED Requirements

### Requirement: Shared delivery in the GTM example
Active GTM and HR chat workflows SHALL use Generate Response followed by SDK Reply. The GTM approval SHALL still gate generation. Direct generation and the GTM webhook SHALL preserve their existing non-chat behavior. Studio SHALL show active usages by SDK identity while excluding retired graphs.

#### Scenario: Resume older work
- **WHEN** a matching previous release has a pending approval, recorded receipt or admitted batch
- **THEN** it resolves its original graph version, approval identity and delivery keys without registering old steps in the active catalog or replaying finished effects
- **AND** unrelated or incompatible releases remain rejected

#### Scenario: Inspect actual step results
- **WHEN** a client inspects a verified Reply, Notify or group result
- **THEN** it reads both text and A2UI from the completed step output, per child for private fan-out, alongside the existing outcome metadata

## ADDED Requirements

### Requirement: Direct SDK notification webhook
The notification-test webhook SHALL bind directly to SDK Notify Group using the verified route and keyed contract for new private conversations. The SDK SHALL supply durable internal delivery. Active project discovery SHALL exclude the retired notification-batch and notification-delivery workflows and any replacement wrappers.

#### Scenario: Direct notification webhook
- **WHEN** an authorized sender submits 2–16 distinct linked recipients through notification-test
- **THEN** the SDK preflights the batch, preserves each supplied key and sends one private root per recipient with paired text and A2UI
- **AND** replay preserves receipts and only eligible failed children may retry

#### Scenario: Reject an invalid batch
- **WHEN** a sender lacks permission or any item is unauthorized, duplicate or targets an existing thread
- **THEN** the whole request fails before any delivery

#### Scenario: Retired routes
- **WHEN** a previous v1 or v2 receipt, pending run or fan-out plan is reopened
- **THEN** only its pinned release resolves the former graphs and trigger identity, while new invocations cannot select retired graphs
