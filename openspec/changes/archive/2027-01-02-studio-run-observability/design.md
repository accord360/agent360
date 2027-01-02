# Design

## Context

The workspace currently fetches batches of 200 and filters only loaded rows. The detail page also requests a run list. The harness already resolves trace IDs from authorized runs and reads VictoriaLogs and VictoriaTraces.

## Goals / Non-Goals

Keep the Studio shell, existing component run pages and saved event history. Preserve authorization and redaction. Avoid exposing arbitrary telemetry queries, credentials, conversation bodies or cross-user matches.

## Decisions

Use a private POST search for typed filters and text so query text stays out of URLs. Work on caller-authorized run metadata and search permitted conversation messages in the caller's own scope. Return matching summaries only. Use stable global ordering before pagination. Retain search state in the route's shared parent, clear it when changing scope and never mount the list on a detail link.

Merge spans by start time and logs by event time with deterministic ties and unknown timestamps last. Keep UTC precision where available, render local time with offsets and preserve links between a log and its span. Provide separate timeline, trace, log, metrics, execution and durable event views. Reuse fixed VictoriaMetrics queries over a five-minute service window anchored near the run. Keep aggregate activity separate from operation totals computed from the selected trace.

## Risks / Trade-offs

- Lookups may lag or fail independently. Show partial data honestly and allow refresh.
- The existing storage API enumerates executions. Bound responses and search terms, cache conversation matches per request and limit private store calls.
- Verify direct links, filtered navigation, responsive widths, denied access and timestamp ties in tests and an authenticated local browser.
