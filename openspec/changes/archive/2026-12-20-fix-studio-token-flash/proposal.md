# Proposal

## Why

Reloading Studio briefly asks connected users for a token because the server renders the form before session discovery starts.

## What Changes

Show a neutral status during the initial catalog request. Keep the current connection flow available after rejection or disconnect.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `studio-configuration` gates credential entry on initial session discovery.

## Impact

Only the Studio web route and its tests change. The gateway and credential storage stay unchanged.
