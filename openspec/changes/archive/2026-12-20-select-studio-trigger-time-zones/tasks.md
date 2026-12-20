# Tasks

## 1. Studio trigger editor

- [x] 1.1 Build a deduplicated list of supported identifiers with UTC first, preserving saved aliases and handling unavailable enumeration.
- [x] 1.2 Replace the time zone text input in TriggerEditor with the shared labelled native select. Preserve recurrence visibility, UTC initialization, review invalidation and validation.

## 2. Verification

- [x] 2.1 Extend trigger plan tests for UTC defaults, alternate zones, legacy aliases, invalid values, duplicate prevention and fallback behavior.
- [x] 2.2 In Chromium with a non-UTC device zone, verify keyboard selection for new schedules and Daily Capacity. Choose America/New_York, check the summary, save, reload and reopen the local draft. Confirm the registered UTC cron is unchanged.
- [x] 2.3 Check visibility for all recurrence modes and both anchored and unanchored intervals. Verify that reopening existing drafts preserves the saved identifier.
- [x] 2.4 Run Studio typecheck, Bun tests and production build. Verify the updated preview on the existing origin without clearing browser data.
