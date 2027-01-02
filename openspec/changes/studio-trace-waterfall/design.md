## Context
The harness and OTLP mirror each operation. Victoria data may predate structured records.
## Goals / Non-Goals
Preserve trace and metric coverage and caller boundaries. Preserve historical telemetry as recorded and exclude arbitrary tags and private message text from exports.
## Decisions
Use reviewed message templates with versioned identifiers. Share classification across local and exported records. Retain legacy signals on demand. Anchor all views before filtering. Walk a time-sorted forest defensively and inspect one span at a time.
## Risks / Trade-offs
Incomplete traces can have missing parents and timestamps. Display gaps explicitly. Rebuilding the local application containers interrupts sessions.

## Operational dashboard and drill-down
Compute run totals, terminal outcomes and nearest-rank latency percentiles from the complete authorized run index before any display limits. Use twelve equal buckets. The server resolves one bounded window ending now or just after the latest visible run, also used for the fixed VictoriaMetrics increases. Distinguish missing measurements from zeroes, report how many run durations contributed and keep service-wide counts separate. Send only bounded recent and failure summaries. Preserve private run filters in memory and use the existing view router.

Use a time-scaled zoomable waterfall with keyboard span search and resizable inspector. Approximate the critical path by following latest-finishing retained children, counting the union of selected time intervals. Explicitly describe missing causality. Relate logs to spans only inside the authorized trace. Preserve legacy severity as unknown.

## Run and message evidence
The conversation store already assigns run-specific incoming, result and reply IDs. Resolve them only through a separate read gated by trace access, run inspection and current caller ownership in the same application. Match exact run IDs, require an unambiguous final message and project only user-facing text. Never use the last thread message, model internals, provider output, tool arguments or results as substitutes. Preserve retention and do not copy bodies into the run. Keep optional span IDs on durable workflow attempts, model attempts and tool calls. Correlate message IDs through opaque references, keep execution ordinals and registered tool labels out of metrics, and use a reviewed telemetry projection. Existing loop metadata supports an action summary even without span IDs. There is no dedicated public plan field today, so report that absence. Lead all run views with the same exchange and describe model/tool measurements separately from harness totals.

## Trigger and operation naming
Retain the root trace at dispatch across checkpoints. Name recorded spans from validated registry targets and fixed activity kinds. Metric and search dimensions continue to use the existing operation vocabulary. Only report delivery on confirmed transport outcomes. Use explicit context for nested calls and preserve gaps for historical data.

## Conversation projections
Build metadata-only relational references from verified canonical records. Use application and caller scope for thread membership, include only exact run and message matches, and tolerate unrelated or missing history. Keep links synchronized on update or removal, including when the message precedes the workflow. Backfill from unambiguous retained data only.

The existing surface mapping gives each application and caller a conversation for a Slack or web thread. Project that ID into `conversations` and store ordered identifiers, roles and recorded run IDs in `conversation_messages`. A recorded ID alone is insufficient for a link. The `workflow_run_messages` view joins the workflow projection and canonical execution context to verify application, caller, conversation and recorded user. This tolerates either write order and keeps scheduled runs without messages valid. The view avoids changing existing workflow rows. Replacing conversation state refreshes its metadata in the same transaction, with work proportional to retained thread size. Deletion cascades through the metadata. Missing and duplicated message IDs cannot establish a link.

## Selected span attributes
Read only reviewed attribute keys and validate values by type and vocabulary before sending them to Studio. Resolve a resource only through the selected span's process reference. Keep context and timing distinct from recorded attributes. Use one field list for both searches, reset the inspector filter when changing spans and preserve waterfall navigation.

Resolve question and reply text from one separately authorized exchange in memory. Require exact opaque message references, with a historical exception for the unique same-run user-message dispatch root with no reference. Show gaps on ambiguous or missing evidence. Only the inspector may match resolved text. Distinguish recorded zero tool calls from missing evidence.

Use the GTM fixture provider and normal application dispatch with synthetic demo turns. Restrict execution to local safe tools, the existing GTM store and local telemetry. Do not send Slack messages, write trace rows manually or change the live provider configuration.

Select action details from current, caller-owned conversation history. Join a retained tool exchange by exact span ID, run and tool identity. Require explicit application approval of structured tool fields and honor retention and redaction. Only resolve step values matching the authorized question or answer. Keep model internals out of Studio. Report excluded tag counts by scope.
Provide a bounded keyboard and pointer separator on desktop and stack panels on narrow screens.
Select roots from authorized summaries before diagnostics and all list operations. Deduplicate by stable run and valid trace IDs. Keep the earliest timestamped root with a stable ID tie-break. Related runs follows explicit edges within authorized summaries and cannot widen the top-level list.
Place general and private conversation searches together above a single row of bounded controls on desktop. Reflow controls for narrow screens.
Classify Key steps centrally in telemetry, including user-facing work, workflow actions, integration calls and diagnostics. Respect explicit false and true, keep ordinary successful storage work low priority, estimate only absent legacy flags on read and never write estimates into stored telemetry. Preserve original tree depth and mark hidden parents.
Compute page boundaries from authorized totals and returned rows. Keep the count visually neutral, group controls on the right and reflow them on small screens. Keep navigation inside the table and return focus to results after a page change.
Reserve inline space for a centered decorative chevron. Suppress the native arrow only visually and let pointer events reach the select.

## Execution graph evidence
Reuse the run exchange and its exact retained message comparisons. Use the attempt span ID when present. For older attempts return message roles keyed by node, visit order and attempt number within that run. Withhold ambiguous matches. Keep content out of topology, telemetry and search. Render each direction independently inside the existing visit list and preserve graph focus and selection.
