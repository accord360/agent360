# GTM harness diagnostics

Both [Compose profiles](../README.md#gtm-compose-profiles) run the same private telemetry stack.
[Sign in](STUDIO.md#gtm-compose-sign-in) using the project Studio token.
Full catalog access and trace permission are required for both views.

## Where to look

- [Dashboard](http://127.0.0.1:3000/) shows run health for the selected hour, six hours,
  day, week or 30 days. **Latest activity** moves the end to just after the last dated run.
  **Return to now** restores the current window. Both run charts and **Harness operations**
  use the displayed interval. The catalog remains available below the dashboard.
- Run volume includes all authorized root starts in the interval, including runs still in progress.
  Success rate divides successes by successes, failures and cancellations combined. Latency
  uses nearest-rank percentiles of terminal runs with known durations. Select a bar for
  one of twelve time buckets. A dash means insufficient data. Recent runs and failures
  each show up to five entries. Their limits do not apply to the charts or totals.
- Harness operations use VictoriaMetrics counter increases grouped by operation and outcome.
  Rates use the selected interval. Sampling, retention and resets may affect these values.
  One workflow may issue many model, storage and tool operations.
- [Runs & traces](http://127.0.0.1:3000/runs) searches authorized history before pagination.
  The top level shows one row per authorized root trace. Explicit children are excluded
  before search, counts and pagination. Legacy roots without a valid trace ID use their
  run ID. Open **Related runs** inside a run to browse its authorized descendants.
  Child run URLs and **Parent run** continue to work. Search by run, trace, workflow,
  agent or diagnostic. Use **Search conversations**
  for a conversation ID or text from a conversation you can read. Message matches include
  the conversation’s runs. Studio sends searches in the body of `POST /v1/admin/runs/search`
  and returns summaries without message bodies. Source is the recorded reply surface or child
  workflow. A dash indicates no source was recorded.
- Filter by status, source and time. Sort by start time, duration or workflow name. Use **Reset**
  to clear the filters. **All runs** returns to the same filters and page during navigation.
  Choose 10, 25 or 50 runs per page below the results. Changing the page size or a
  filter returns to the first page. For three or more pages, type a page number and
  press Enter to jump directly to it. Escape restores the current page number.
  Search text stays out of deep links. Diagnostic filters use retained logs when available.
  If that lookup times out, Studio warns that some matches may be missing.
- Open `/runs/<run-id>` directly to inspect one run. **Timeline** orders span starts and log
  events by timestamp with unknown times last. Times are local. Expand a row to see its UTC
  timestamp and isolate matching span IDs. The **Logs** view contains only log events.
  Elapsed time starts at the first timed span, retained span event or log, even when
  earlier than the run record. Filtering or changing views keeps that origin.
  **Traces** groups children under their recorded parent. Expand or collapse branches
  and select an operation to inspect timing, identifiers, diagnostics, retained span
  events and matching logs. Detached rows have missing or inconsistent parent links.
  With no spans, timed step attempts appear separately when available.
  **Key steps** isolates triggers, workflow actions, agents, model and tool calls,
  integrations, delivery and diagnostic outcomes. Routine successful storage calls stay
  in the full view. New spans record a boolean `agent360.key_step`. A producer can set
  `Operation::set_key_step` explicitly. The same rule classifies older spans at read time
  with a legacy label. Search for `agent360.key_step=false` to find routine operations.
  The filter keeps the full time scale and parent IDs, independent of **Critical path**.
  Search for a span, zoom the time scale or adjust inspector width. The approximate critical
  path follows the latest-finishing branch and measures the union of its timed intervals.
  Parent links alone cannot establish which parallel work blocked completion.
  Drag the divider or focus it and press the arrow keys to resize the inspector. On a
  narrow screen the inspector sits below the chart. Search attributes by key or value
  and choose a group to limit the results. Escape or **Clear** resets the filter.
  Values retain their stored types. Scope, resource, event and context fields are
  grouped separately, and excluded telemetry fields contribute to a withheld count.
  **Logs** supports severity filtering and links to matching spans. Legacy severity is unknown.
- The run exchange shows the question, recorded steps, model turns, tool outcomes and
  final response when retained. Missing span links, absent public plans and unreadable
  messages stay explicit. A recorded response does not establish successful delivery.
  The exchange endpoint requires trace access and same-caller run and conversation ownership.
  It reads exact run-specific messages separately, without caching or guessing from nearby turns.
  A matching opaque reference links the question or reply to a span. For earlier traces,
  the unique same-run user-message dispatch root can resolve the question. Only a single
  successful reply directly beneath that root on a trace without conflicting runs qualifies
  for historical reply resolution. Resolved text is searchable inside the selected inspector
  and stays outside the waterfall search and telemetry.
- Execution shows input and output for each selected step attempt when the text
  matches exactly one authorized message. Studio uses the attempt span ID or, for
  older records without one, the same run's node, visit order and attempt number.
  Missing or ambiguous links leave the value unavailable. Model timing,
  retry and call metadata are shown when retained. Studio does not display private model
  reasoning, raw prompts or raw completions. A tool detail requires retained history, an
  exact run, agent, step, attempt, tool and span match and a developer-approved projection.
  GTM permits reviewed qualification fields and pilot categories. Other company names
  are masked in structured tool details. Zero measured calls and unavailable evidence
  are distinguished. The live GTM model guard continues to exclude the sample calculator.
  The Northwind Demo and Contoso Demo turns use the test-only offline GTM provider and
  the registered qualification tool. These persistent local test runs count in run health.
- New application logs use reviewed milestones such as model responses and delivery,
  with severity, duration, operation, outcome, trace and span IDs and available reason
  codes. OTLP uses the `agent360.application` event and `agent360.log.version` log
  attribute. Spans with reason codes carry an `agent360.diagnostic` event.
  Routine successful reads and writes still contribute spans and metrics.
  Studio hides legacy success logs by default. Use the toggle or search to include
  them. Legacy entries have no inferred message or severity. The inspector omits raw
  error bodies, arbitrary tags and unrecognized events. Durable workflow events
  remain separate from timestamped span diagnostics.
- **Execution** shows the recorded workflow path and agent loops. **Events** shows durable
  transitions. Expand **Run context** for release, access and pinned configuration.
  A run may finish before later Slack updates. Where creation time is missing, Studio labels
  the first attempt. A successful run can include a recovered stage error or policy fallback.
- **Metrics** separates measured model and tool activity from other trace operations. The separate VictoriaMetrics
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

Span names may include a registered model, tool, app operation or MCP server and method.
Metrics use stable operation names. Turn, call and attempt numbers and opaque message
references help correlate spans and logs without copying tool payloads or message text.

PostgreSQL and SQLite project canonical conversation state into `conversations` and
`conversation_messages`. Join `workflow_run_messages` on application, caller and workflow
run ID for exact incoming and reply links. The view also checks the conversation and
recorded user. An absent link is normal for a scheduled run or incomplete history.
The projections store metadata only and follow canonical updates and deletes.
Opening a store backfills unambiguous retained records without rewriting old telemetry.

Direct asynchronous OTLP/HTTP uses these internal endpoints and persistent named volumes.

| Service and image version | Ingest | Studio reads |
| --- | --- | --- |
| [VictoriaLogs v1.53.0](https://docs.victoriametrics.com/victorialogs/data-ingestion/opentelemetry/) | 9428 /insert/opentelemetry/v1/logs | [LogsQL](https://docs.victoriametrics.com/victorialogs/querying/) by trace ID |
| [VictoriaTraces v0.12.1](https://docs.victoriametrics.com/victoriatraces/data-ingestion/) | 10428 /insert/opentelemetry/v1/traces | [Jaeger](https://docs.victoriametrics.com/victoriatraces/querying/) by trace ID |
| [VictoriaMetrics v1.148.0](https://docs.victoriametrics.com/victoriametrics/url-examples/#opentelemetryv1metrics) | 8428 /opentelemetry/v1/metrics | Bounded range queries at /api/v1/query |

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
