---
name: victoria-logs
description: Query Agent360 lifecycle records in VictoriaLogs by execution trace ID or operation and time. Use to confirm classified errors, retries or event timing without exposing log bodies or secrets.
---

# VictoriaLogs for Agent360

Use the [read-only query helper](../_shared/victoria.py) from the project root with the intended local Docker context and Compose project. It queries the private LogsQL endpoint through the running GTM harness and projects time, operation, outcome, reason and correlation IDs.

```sh
python3 .agents/skills/_shared/victoria.py logs --trace "$TRACE_ID"
python3 .agents/skills/_shared/victoria.py logs --operation identity --minutes 5 --end "$END" --summary
```

- Use the execution trace ID from VictoriaTraces or Studio. A check nonce, run ID or Studio inspection trace will not select the same events. Repeat `--trace` for up to 50 IDs. An ID lookup without time flags searches retained records. Operation searches default to the last five minutes.
- Specify `END` as an ISO 8601 instant with offset or Z. Narrow a capped query or raise `--limit` from 200 up to 2000. Compare time in UTC and pair records by trace ID and span ID. Count retries separately from unique workflows.
- Identify the first actionable reason code in the chain. For example, `identity_not_linked` after successful Slack authentication indicates a missing application member mapping. Confirm the active workspace and host policy before suggesting changes. A log lookup grants no authority to link users.
- Distinguish an empty search from an unavailable store or failed export. Avoid raw payloads, tokens and user content. Summarize the supporting operation, timestamp and code.

See [signal fields](../../../packages/adapters/src/observability/victoria.rs) and [reason codes](../../../packages/core/src/telemetry/diagnostics.rs).
