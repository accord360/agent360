# Proposal

## Why

The workspace runs view splits a narrow list and an inspector even on direct links. A developer needs a full list to locate a conversation and one ordered record of what happened on a selected run.

## What Changes

- Give the run list and detail route independent layouts, data loading and refresh. Preserve main Studio navigation.
- Search authorized runs and conversations, filter by source, time and status, and sort and paginate across the matching history.
- Correlate retained traces, logs and timings in order. Show execution evidence and separate service-wide VictoriaMetrics from measurements for the selected trace.

## Capabilities

### Modified Capabilities

- `platform-observability` adds Studio run discovery, detail navigation and correlated signal inspection.

## Impact

Studio browser, gateway, private harness, authorized run summaries, Victoria read paths, tests and documentation. No new exporter, public endpoint, database migration or recording of message content in telemetry.
