# Proposal

## Why

GTM currently registers two single-step workflows to run one notification webhook. The SDK already owns authorization, per-recipient delivery and durable fan-out. Requiring two project graphs obscures which workflow logic belongs to the application.

## What Changes

- Bind notification-test directly to SDK Notify Group using the existing keyed request and Slack notification route.
- Remove both project wrappers and their source bindings from active discovery. Keep Notify and Notify Group reusable.
- Preserve older receipts and pending work by resolving exact retired releases and their trigger destinations during recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sdk-messaging-steps` covers direct keyed webhook execution, project discovery and recovery compatibility.

## Impact

Changes application registration, dispatch and validation, GTM setup and documentation. Existing delivery protocols and durable data formats remain intact.
