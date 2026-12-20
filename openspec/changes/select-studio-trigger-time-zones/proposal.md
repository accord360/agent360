# Proposal

## Why

Studio asks editors to type an IANA time zone when planning a schedule. A dropdown makes valid choices discoverable and avoids spelling errors.

## What Changes

- Offer UTC first and select it for new schedules regardless of the device time zone.
- Let editors choose supported alternate zones and retain saved values when reopening drafts.
- Keep the existing visibility rules and inactive local draft behavior.

## Capabilities

### New Capabilities

- `studio-configuration` covers schedule planning in Studio. This adds a requirement alongside the pending configuration specification in `compose-agents-and-configure-studio`.

### Modified Capabilities

None in the accepted specifications.

## Impact

The change affects Studio's trigger editor, schedule option generation and tests. The stored plan format, registered UTC cron schedules, runtime execution and APIs stay unchanged.
