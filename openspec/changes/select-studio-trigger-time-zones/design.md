# Design

## Context

Triggers.tsx shares TriggerEditor between new and registered drafts. The schedule plan already defaults to UTC and triggerPlans.ts validates identifiers using Intl.DateTimeFormat. The current free-text input lets editors enter invalid identifiers.

## Goals / Non-Goals

Editors can discover valid zones, use the keyboard and reopen existing selections. Changes to dispatch, time conversion, server configuration and storage are out of scope.

## Decisions

- Reuse the shared Accord360 NativeSelect and NativeSelectOption controls used for recurrence. Keep the existing label, visibility conditions and update path so changing a selection clears an outdated review.
- Use Intl.supportedValuesOf("timeZone") for the browser's list. Prepend UTC, remove duplicates and sort alternatives by identifier. A static list would require maintenance as timezone data changes.
- Include any saved identifier missing from the list. Preserve the literal string, including valid aliases, and retain existing validation on save. Only initialize missing selections to UTC.
- Use the existing browser draft scope and schedule summary. No migration is needed.

## Risks / Trade-offs

Browser zone lists vary. If enumeration is unavailable, keep UTC and the current selection available and explain the limited list. Verify a valid saved alias and a rejected unknown identifier. Native keyboard navigation depends on the browser, so exercise it in Chromium.
