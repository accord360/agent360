---
name: victoria-metrics
description: Read Agent360 operation counts, failure rates and average latency from the private VictoriaMetrics service. Use for aggregate health, comparing time windows, or checking whether a traced failure is widespread.
---

# VictoriaMetrics for Agent360

From the repository root, use the [read-only query helper](../_shared/victoria.py) with the intended local Docker context and Compose project. It uses the running GTM harness and the same counter names as the Studio dashboard.

```sh
python3 .agents/skills/_shared/victoria.py metrics
python3 .agents/skills/_shared/victoria.py metrics --operation slack.accept --minutes 5 --end "$END"
```

- Set `END` to an ISO 8601 instant with a timezone offset or Z. The default is now. Windows span 1–60 minutes. Compare equal windows using explicit end times. Leave room for the OTLP export interval at the window boundary.
- The helper groups counter increases by operation and outcome. `increase` counts completed operations, including retries. `mean_ms` is 1000 times the corresponding duration sum increase divided by the count. A missing duration series gives a null mean.
- For a failure percentage, divide failed increases by all increases for that same operation and window. State which outcomes count as failures. Avoid double counting nested operations. A zero denominator has no measurable rate.
- Distinguish a failed query, no series, and existing series with no increase. Count changes may differ from trace counts because of exports, retries, sampling and resets. Use VictoriaTraces or VictoriaLogs for individual events. Avoid attributing an aggregate to a single user, message or workflow.

See the [dashboard calculations](../../../packages/adapters/src/observability/victoria.rs) and [telemetry configuration](../../../docs/OBSERVABILITY.md). Keep the stores on the private network.
