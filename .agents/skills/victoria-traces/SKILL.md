---
name: victoria-traces
description: Inspect Agent360's private VictoriaTraces spans by trace ID or operation and time window. Use to locate the last successful step or first failed span for a stalled Slack, Web, workflow, tool or provider request.
---

# VictoriaTraces for Agent360

From the project root use the [read-only query helper](../_shared/victoria.py). It reaches the private Jaeger API through the running GTM harness. Use the intended local Docker context and Compose project. No startup, credentials on the host or port forwarding is needed.

```sh
python3 .agents/skills/_shared/victoria.py traces --operation slack.accept --minutes 10 --summary
python3 .agents/skills/_shared/victoria.py traces --operation slack.accept --minutes 5 --end "$END"
python3 .agents/skills/_shared/victoria.py traces --trace "$TRACE_ID"
```

- Give `END` an ISO 8601 offset or Z. Default is now. Searches cover 1–60 minutes and at most 100 traces. Narrow the window when `at_limit` is true. The helper converts seconds to Jaeger microseconds and reports UTC.
- A Studio check ID, run ID and trace ID can all look like 32 hex characters. Use the execution trace ID from Runs & traces or find it by operation and time. Studio polling creates separate `agent360.admin` traces. An event rejected before dispatch may have no run.
- The search selects traces containing an operation. Read all returned spans. Group by trace and follow parent IDs, outcomes and reason codes. Multiple attempts can represent one delivery. Timing alone cannot identify a specific message.
- For Slack, check `slack.auth`, `slack.accept`, `identity`, `slack.queue`, `slack.work` and `reply`. The first failure often explains a parent rejection. A bot identity probe alone cannot prove ingress. Check for a successful reply after the run completes.
- For correlation, use the trace ID in VictoriaLogs. Compare aggregate trends in VictoriaMetrics. Report the time window, decisive span and evidence limits. If no data appears, verify the project, sampling, export delay and retention before drawing conclusions.

See [observability](../../../docs/OBSERVABILITY.md) and [operation names](../../../packages/core/src/telemetry.rs). Keep telemetry private. Access changes and live messages are separate actions.
