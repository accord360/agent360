# Acceptance evidence — 2026-11-29

## Architecture and local behavior

The final public API is Application, ApplicationConfig and AgentLoop. Adapters own
bootstrap/incoming API+CLI/outgoing integrations; SDK exposes those APIs. Agents
own their policy; no separate policy list/map exists. Central bootstrap enables
channels and policies grant per-agent permission. All macro implementations are in
packages/macros. Workspace checks/lint/tests and dependency-direction inspection
passed. Authoring includes invalid-provider/missing-argument compile-fail coverage.

## Compose persistence

The finalized GTM agents image was tested in an isolated Compose project with its
own port/network and retained PostgreSQL volume. A harmless tracked fixture run
was created, both API and DB containers were force-recreated, both IDs changed,
and the entire run snapshot remained identical. Isolated containers/networks were
removed without deleting the volume; the working live stack was untouched.

Reproduce using a locally built image:

```sh
docker build -t agent360-acceptance-current -f apps/examples/gtm-agents/Dockerfile .
python3 scripts/check-compose-persistence.py --image agent360-acceptance-current
```

The script never loads the real .env or Slack credentials and never removes a
volume. Its synthetic run is direct workflow execution and sends no Slack reply.

The opt-in PostgreSQL test `postgres_reopen_users_memory_and_approval_continuation`
also passed against that isolated volume with a temporary loopback-only database
container. It exercised persisted users, memory, approval and reopen behavior. The
temporary container was stopped and its data volume retained.

## Slack evidence and exact remaining acceptance

The existing current HTTP deployment accepted three real user events after the
user-confirmed member was linked through the supported command. Matching workflows
succeeded and each GTM-authored reply was marked sent after Slack returned success.
The configured public HTTP URL challenge, bot authentication and required scopes
also passed. No assistant-generated Slack test message/reply was sent.

Local tests cover signatures, replay, challenge, scoped routes, duplicate logical
events, approval authorization, Socket acknowledgment/reconnect/redelivery,
outbound rate limits and uncertain-send reconciliation. These are fixtures.

The original fixture run left live Slack verification open. See
[live Slack acceptance](#live-slack-acceptance) for the completed checks.

## Local observability and Socket readiness

The user subsequently selected Socket Mode while retaining ngrok. The tunnel
preflight now accepts HTTP or Socket Mode with a validated HTTPS origin; its
restricted traffic policy remains unchanged. The current API was rebuilt and
recreated alone. PostgreSQL and ngrok container IDs and the existing member's
canonical identity link were verified unchanged.

Live logs confirmed one Socket client, a successful secure WebSocket handshake
and Slack's `hello` message. Authenticated `/v1/metrics` returned one active Slack
connection; an unauthenticated scrape returned 401. A scan of captured API logs
found none of the configured credential values. This establishes connection
readiness, not live event, approval or reply delivery. No Slack test message was sent.

Local text/JSON logs, correlated spans and bounded operation count/latency/in-flight,
retry and connection metrics cover implemented startup, transport, execution,
identity, storage and delivery boundaries. The examples initialize stderr logging;
libraries retain caller-owned subscribers and optional telemetry sinks. No remote
exporter is enabled. See APPLICATION.md for configuration and precise limits.

Formatting, strict workspace Clippy, workspace tests, the echo demo and all twelve
strict OpenSpec validation items passed. The workspace test run retained its one
ignored opt-in PostgreSQL test; the earlier isolated PostgreSQL evidence above is
separate. New tests cover secret-safe lifecycle/error logs, async/blocking trace
propagation, metrics authentication, bounded labels and internal-header spoofing.

## Scope limits

SQL adapters and container recreation do not establish production failover or
arbitrary exactly-once effects. Model providers now have offline protocol coverage
(see [PROVIDERS.md](PROVIDERS.md)); live provider acceptance remains unverified.
Model-token streaming, cancellation and Studio UI remain deferred. Renamed app/graph records are not silently
migrated; existing user data and credential values remain preserved.


## Shared model providers — November 30, 2026

The `unified-model-providers` change implements one core ModelProvider interface
with OpenAI Chat Completions, Anthropic Messages and Gemini Developer API adapters.
Shared inference options expose effort and distinct thinking configuration with
conservative model profiles and local validation. See [PROVIDERS.md](PROVIDERS.md)
for supported APIs, configuration, migration and precise limitations.

Offline evidence: formatting/check, locked workspace check, strict all-targets
Clippy and the locked workspace suite passed (103 tests passed; one opt-in
PostgreSQL test ignored). Eleven provider integration tests cover native HTTP
mapping, tool rounds, application registration, direct model tasks, inference
controls, opaque thinking context, invalid batches, safe failures and transport
bounds. Three core contract tests cover serialization, history and validation;
routing regression coverage rejects non-final or malformed selections before dispatch.
The Echo demo and GTM/workflow help smoke commands passed. Strict OpenSpec
validation passed all 13 specs/changes. Local fixture tests require permission to
bind loopback sockets. No paid live provider calls were made; vendor live
conformance, streaming, async cancellation and production guarantees remain unproved.

## Low-cost Gemini runnable configuration — November 30, 2026

The GTM/HR Compose API now defaults to Gemini `gemini-3.1-flash-lite`, with minimal
thinking, 1024 output tokens and four model calls per invocation. Direct Cargo
retains explicit fixture/Gemini selection and defaults to fixtures; Echo remains
credential-free. Tests verify both agents' real-provider registration, override
behavior, missing-key preflight and secret-safe CLI listing without model calls.
The generated environment template and Compose configuration validate. Formatting,
locked workspace check, strict all-targets Clippy and workspace tests passed:
106 tests passed; the one opt-in PostgreSQL test remains ignored. Echo and
GTM/workflow help smoke checks passed; strict OpenSpec validation passed all 13
items. Official pricing/model/deprecation sources are linked in the GTM README.
No paid calls, commits, pushes or changes to private credential files were made.

## Main-agent chat progress — November 30, 2026

Common lifecycle events now flow through the annotated main agent, model/tool
loop and queued workflows. Slack updates one thread message during execution and
replaces it with the answer or a generic failure. API SSE exposes separate live
status frames with bounded buffering and explicit overflow notification. These
events contain phase and tool names, never private reasoning, arguments or results.

Formatting, locked workspace check, strict all-targets Clippy, Echo/help smoke
checks and workspace tests passed: 119 passed; one opt-in PostgreSQL test ignored.
Offline fixtures verify ordering, early delivery during a blocked model call,
workflow observer restoration, disconnects, Slack message replacement, duplicate
suppression, ambiguous creation and rate-limited terminal cleanup. Strict OpenSpec
validation passed all 13 items. The Compose API was rebuilt; its required database
service was started with the existing volume preserved. API health returned 200
and Slack Socket Mode reported ready with the configured low-cost Gemini model.
No synthetic Slack message or live model request was sent for this enhancement;
live visual progress acceptance remains unverified. See [PROVIDERS.md](PROVIDERS.md)
for transient replay, synchronous delivery and ambiguous-network limitations.

## Native surface indicators — November 30, 2026

Slack now defaults to the native thinking/loading indicator with phase labels and
separate final replies. Explicit clearing covers success, failure and approval
pause, with persisted retry windows for rate-limited cleanup. Legacy persisted
message-mode records retain their original timestamp. CLI activity uses stderr
while final output stays on stdout; live web SSE includes explicit active state.
No web chat or Studio frontend is claimed.

The workspace suite passed 124 tests with one opt-in PostgreSQL test ignored;
an additional legacy-record migration regression then passed with the adapter
suite (28 tests). Final formatting, locked workspace check, strict all-targets
Clippy, Echo demo and all 13 strict OpenSpec validations passed. No paid model
call or synthetic Slack message was used for this refinement.

Only the Compose API was rebuilt. Its health endpoint returned 200, Socket Mode
reported ready and the authorized sender binding remained in the same verified
workspace. The updated authenticated manifest endpoint was fetched and its output
applied to the installed Slack app. Slack confirmed saving and successful
reinstallation. A read-only auth check verified that the existing configured bot
token remains valid and now has assistant:write and chat:write. The manifest uses
agent_view, disables Tasks and advertises no unsupported cancellation events.
Native indicator visibility on a fresh real Slack request remains unobserved;
protocol behavior is verified with offline fixtures, not a live UI recording.

## Slack Markdown replies — November 30, 2026

Read-only inspection of the reported Slack thread confirmed that the original
answers retained line breaks but standard Markdown was sent as legacy mrkdwn.
Final replies now use native Markdown blocks with full plain fallback text,
including legacy message-mode replacements. Offline protocol coverage verifies
headings, bold, nested lists, links, fenced code, line-break preservation and
idempotent delivery, plus Unicode character limits and oversized plain fallback.
The locked workspace suite passed 127 tests with one opt-in PostgreSQL test
ignored. Formatting, workspace check, strict all-targets Clippy and all 13 strict
OpenSpec validations passed. No original Slack message was edited or synthetic
message sent; real visual confirmation applies to subsequent user-driven replies.

## Grounded GTM lead intake — November 30, 2026

GTM qualification now requires user-supplied company, positive integer seats and
nonnegative integer monthly USD budget. Company-only requests ask for missing
quantities locally, before upstream inference. An app-owned provider decorator
checks every proposed qualification call against conservative user-only intake;
assistant replies, tool results and memory cannot confirm facts. The offline
fixture uses explicit supplied values instead of fixed samples. Existing scoped
user history combines partial answers; explicit company changes reset quantities.
Unsupported/uncertain wording asks for explicit details; this is not a general
NLP or CRM truth verifier. Supported forms/limits are in the GTM README.

Offline tests prove no upstream call for missing details, no tool invocation for
invented arguments, correct partial and zero-budget behavior, uncertainty/range/
annual-currency rejection, ignored assistant/tool/memory values, same-thread
follow-ups and isolation from other threads/company changes. Complete-input
fixture demos remain deterministic. Formatting, locked workspace check, strict
all-targets Clippy, workspace tests (133 passed; one optional PostgreSQL test
ignored), Echo demo and all 14 strict OpenSpec validations passed. No paid model
call or synthetic Slack message was used.

The final Compose API image was rebuilt and verified healthy (HTTP 200), with
Gemini Flash-Lite configured, Socket Mode ready and the existing authorized
Slack sender mapping preserved. A direct local invocation through that deployed
configuration with “Qualify Acme” returned only the seats/monthly-USD-budget
clarification. This path short-circuits upstream inference and did not send a
Slack message. Fresh live Slack display for this behavior was not exercised.

## Harness cancellation and deadlines — November 30, 2026

Shared execution control now propagates through model/tool loops, nested workflows
and parallel branches. Durable root cancellation is owner/operator authorized,
terminal on replay/recovery and distinct from deadline expiry. Absolute deadlines
survive queue/approval waits and cannot be extended on resume. Completed effects,
outputs and tool history remain recorded; custom synchronous code stays cooperative.
Built-in provider HTTP header/body waits interrupt locally without automatic retry.

API/CLI cancellation and early SSE run identifiers are implemented. Signed Slack
Stop verifies installation, linked sender, agent/channel/thread and timestamp,
then durably snapshots targets so retries cannot stop later turns. Native lifecycle
processing/active and compatibility labels are cleaned up on terminal outcomes;
old cleanup cannot clear a newer turn's indicator. The generated manifest includes
agent_session_stopped without new OAuth scopes.

Final formatting, locked workspace check, strict all-targets Clippy, workspace
tests (146 passed; one optional PostgreSQL test ignored), Echo demo and all 15
strict OpenSpec items passed. Focused SSE timing also proved the run ID arrives
while a model is blocked. Fixtures cover durable/queued/active/paused/nested/parallel
control, retained effects, expired approvals, owner isolation, HTTP interruption,
Stop replay/scope and native cleanup.

Only the Compose API was rebuilt. Health is 200, the effective timeout is 120000 ms,
Gemini Flash-Lite and credentials are preserved, and Slack Socket Mode connected
without auth/read failures. The authorized sender mapping remains intact. A
read-only-target preflight confirmed the deployed cancel route rejects an absent
run. The endpoint-generated manifest was applied in Slack, which confirmed saved
message.im and agent_session_stopped subscriptions. No paid inference, live Stop
click or synthetic Slack message was performed. Cross-process prompt interruption,
hard custom-code preemption and vendor-side cancellation/billing remain unproved
or explicitly outside this implementation; see [RUN_CONTROL.md](RUN_CONTROL.md).

## Live Slack acceptance

On December 19–20, 2026, the dedicated Slack installation received real DMs,
accepted interactive approvals and delivered threaded Web API replies in both
Socket Mode and HTTP mode. The GTM fixture supplied deterministic answers.

A temporary build closed the first live WebSocket after hello. The client
reconnected without restarting. Withholding the first acknowledgment for
RetryLabs caused Slack to resend the same event about 3.3 seconds later.
Both attempts produced a single workflow and one final answer.

With the socket listener stopped, the HttpLabs event and approval callback
both returned HTTP 200. One workflow completed and the tester confirmed the
threaded result. See the [archived checklist](../openspec/changes/archive/2026-12-20-agent-platform-foundation/tasks.md).
