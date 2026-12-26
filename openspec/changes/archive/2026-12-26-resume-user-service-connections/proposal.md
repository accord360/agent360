# Proposal

## Why

A verified user should be able to finish a Slack request when personal access is missing without retyping it or changing the operation's approved credential source.

## What Changes

- Persist a private connection wait and surface Connect in the original authorized channel.
- Bind authorization to the verified user, tenant, origin, service, scopes and pending run. Resume that exact run once after revalidation.
- Resolve personal grants for the initiating user and recheck approved shared operations separately. Never substitute one for the other. Handle denial, revocation, timeout, cancellation and restart without exposing secrets.

## Capabilities

### New Capabilities

### Modified Capabilities

- `service-connections` — Extend revocable leases with secure user authorization and durable continuation.

## Impact

Depends on `pin-trigger-execution-identity`. Affects trusted adapters, callbacks, private state, Slack and web presentation, runtime controls and pending-run inspection. System runs never enter user authorization. Use the scoped configuration and connection tables from change 5. Connect handles personal access only.
