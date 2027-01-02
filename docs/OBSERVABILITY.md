# GTM harness diagnostics

Both [Compose profiles](../README.md#gtm-compose-profiles) run the same private telemetry stack.
[Sign in](STUDIO.md#gtm-compose-sign-in) using the project Studio token.
Full catalog access and trace permission are required for both views.

## Where to look

- [Dashboard](http://127.0.0.1:3000/) → Harness activity queries VictoriaMetrics independently
  of run selection. Refresh for the last five minutes ending at the server timestamp shown in
  local time. Counts are counter increases grouped by operation and outcome. Rates divide by five
  minutes. Mean durations divide histogram sum increases by operation counts. A dash means
  latency is missing. Sampling and resets may affect short windows. A workflow may issue many
  model, storage and tool operations. Never sum these as a count of runs.
- [Runs & traces](http://127.0.0.1:3000/runs) searches authorized history before pagination.
  Search by run, trace, workflow, agent, parent run or diagnostic. Use **Search conversations**
  for a conversation ID or text from a conversation you can read. Message matches include
  the conversation’s runs. Studio sends searches in the body of `POST /v1/admin/runs/search`
  and returns summaries without message bodies. Source is the recorded reply surface or child
  workflow. A dash indicates no source was recorded.
- Filter by status, source and time. Sort by start time, duration or workflow name. Use **Reset**
  to clear the filters. **All runs** returns to the same filters and page during navigation.
  Search text stays out of deep links. Diagnostic filters use retained logs when available.
  If that lookup times out, Studio warns that some matches may be missing.
- Open `/runs/<run-id>` directly to inspect one run. **Timeline** orders span starts and log
  events by timestamp with unknown times last. Times are local. Expand a row to see its UTC
  timestamp and isolate matching span IDs. The **Logs** view contains only log events.
  **Traces** shows a waterfall and hides routine successful storage work by default.
  With no spans, the waterfall uses timed step attempts when available.
- **Execution** shows the recorded workflow path and agent loops. **Events** shows durable
  transitions. Expand **Run context** for release, access and pinned configuration.
  A run may finish before later Slack updates. Where creation time is missing, Studio labels
  the first attempt. A successful run can include a recovered stage error or policy fallback.
- **Metrics** groups the selected trace’s measured operations. The separate VictoriaMetrics
  table covers the whole harness over five minutes ending one minute after completion
  (or creation if the end is missing), capped at the current time. This gives the exporter
  time to report activity. A long run may span more than this window. Metrics, logs and
  traces can be unavailable independently. Refresh to pick up delayed exports.
- For host logs run `docker compose --profile gtm-agents logs --since 10m example-gtm-agents-harness example-gtm-agents-studio-web`.
  Set `AGENT360_LOG_FORMAT=json` for JSON harness stderr. The Studio gateway emits local
  HTTP status, elapsed time and the admin request trace ID. An admin inspection is its own
  request. Use the selected workflow trace ID for execution. The authenticated harness endpoint
  `GET /v1/metrics` provides process counters, durations, retries and classified reasons.

## Interpreting failures

Signals cover ingress, identity, Slack queue acceptance, dispatch, worker execution, workflow
steps and checkpoints, storage reads and writes, agent and model turns, provider HTTP and parsing,
tool validation and execution, policy fallback, retries, status updates and reply delivery.
A queued event is awaiting work. A delivery operation can include deduplicated status cleanup.
Look for a reply operation before inferring delivery of a final answer. Retry and status activity
can outlive the final step. No trace proves that a person read a reply.

A successful provider HTTP operation followed by `gemini_malformed_function_call` means Gemini
reported an unusable call. The vendor's private reasoning and arguments are unavailable.
Look for subsequent tool validation, tool execution and a reply. Distinct parser codes identify
unknown or empty parts, unexpected tool calls and other finish reasons. Qualification missing,
mismatch and guard diagnostics distinguish incomplete inputs, conflicting arguments and
a blocked unverified decision. See [GTM intake](../apps/examples/gtm-agents/README.md#qualification-in-a-thread).

## Storage and privacy

Direct asynchronous OTLP/HTTP uses these internal endpoints and persistent named volumes.

| Service and image version | Ingest | Studio reads |
| --- | --- | --- |
| [VictoriaLogs v1.53.0](https://docs.victoriametrics.com/victorialogs/data-ingestion/opentelemetry/) | 9428 /insert/opentelemetry/v1/logs | [LogsQL](https://docs.victoriametrics.com/victorialogs/querying/) by trace ID |
| [VictoriaTraces v0.12.1](https://docs.victoriametrics.com/victoriatraces/data-ingestion/) | 10428 /insert/opentelemetry/v1/traces | [Jaeger](https://docs.victoriametrics.com/victoriatraces/querying/) by trace ID |
| [VictoriaMetrics v1.148.0](https://docs.victoriametrics.com/victoriametrics/url-examples/#opentelemetryv1metrics) | 8428 /opentelemetry/v1/metrics | Fixed five-minute queries at /api/v1/query |

The one-shot telemetry-init generates a private password on a separate volume.
Only the harness and stores mount it read-only. The internal Docker network uses HTTP
with authentication and no published ports. Keep untrusted workloads off this network.
The browser has no store credentials or query interface. Never forward these endpoints through ngrok.
Store queries are bounded to 12 concurrent requests per harness, 1.2 seconds each, 4 MiB per response
and 2,000 log rows per search. The harness projects reviewed fields. Identifiers belong on
logs and spans only. Avoid logging credentials, messages, tool payloads or provider bodies.

Set `AGENT360_TELEMETRY_RETENTION` (default 7d) for store-native retention.
Deletion follows store maintenance schedules. Monitor disk use separately.
Change `AGENT360_TELEMETRY_SUBNET` if the private subnet overlaps another network.
The recent harness cache uses `AGENT360_TRACE_CAPACITY` (default 20000 in Compose, 0 disables
the cache). Export continues when the cache is disabled. Sampling, bounded batch queues,
shutdown or an outage can lose signals. Metrics export every ten seconds. Indexing can lag.
Studio retries recent empty trace lookups up to three times. Refresh runs if needed.

PostgreSQL remains authoritative for workflow state. Without retained spans Studio labels
saved step attempts separately. A missing span cannot be reconstructed. Unavailable stores
do not block workflow execution. During an outage Dashboard reports unavailable separately
from an empty window. Restart with volumes intact. Avoid `down -v`.

## Project telemetry skills

Use the project skills under `.agents/skills` to inspect the running local Compose stack. The [shared read-only helper](../.agents/skills/_shared/victoria.py) uses Python 3.9 or later and Docker Compose. It uses the private harness connection and prints only selected telemetry fields.

- [VictoriaTraces](../.agents/skills/victoria-traces/SKILL.md) finds the first failed operation and the surrounding spans. For a missing Slack run, start with `slack.accept`.
- [VictoriaLogs](../.agents/skills/victoria-logs/SKILL.md) checks reason codes and event ordering against the same trace and span IDs.
- [VictoriaMetrics](../.agents/skills/victoria-metrics/SKILL.md) compares aggregate counts and mean durations by operation and outcome.

Use the same time window for all three. A Studio test nonce identifies the DM challenge. It is separate from the trace ID. Repeated Slack deliveries can generate several traces for one DM.
