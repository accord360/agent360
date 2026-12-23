# Run cancellation and deadlines

Checkpointed root workflows support durable cancellation and absolute deadlines.
Nested agents/workflows and parallel branches inherit the root control. Cancelling
a run prevents later model calls, tools and graph transitions once observed.
Completed effects, step outputs, attempts and tool exchanges remain recorded;
cancellation never rolls them back. Cancelled graphs are terminal on replay and
recovery. `GraphRun.stop_reason` distinguishes `cancelled` from
`deadline_exceeded`; both use run status `cancelled` and omit a final success answer.

## Configure deadlines

`RuntimeSettings.run_timeout_ms` defaults to `Some(120_000)`. Set `None` to disable
that default. GTM/HR exposes `AGENT360_EXAMPLE_RUN_TIMEOUT_MS`, default `120000`;
`0` explicitly disables the configured default. Compose forwards this setting.
Model-call counts, output bounds and provider transport timeouts remain separate.

SDK callers can supply an earlier absolute deadline:

```rust,ignore
let context = Invocation {
    deadline_unix_ms: Some(unix_time_ms() + 30_000),
    ..Invocation::default()
};
let run = app.run_workflow("workflow", "unique-root-id", input, context)?;
```

The effective deadline is persisted at admission, so queue time and approval waits
count. Resume/replay cannot extend it. Expired queued/paused runs are finalized
without starting a new task; recovery observes expiration even without a new
approval. Deadline state uses the host's wall clock. Existing runs with no saved
deadline receive the configured default on their next execution. Run IDs must not
be reused to restart cancelled work; create an explicit new run instead.

## Stop from API, CLI or SDK

`POST /v1/runs/{run}/cancel` uses the same bearer identity as run inspection.
Only the root's owning caller or a configured operator may cancel it. Child IDs
are rejected: stop the root to stop its descendants. The response contains
`requested: true` and a run snapshot. An active synchronous operation may still be
finishing, so a snapshot can remain `running` after request acceptance. Inspect
the run/events for the terminal result. Cancelling an already succeeded/cancelled
run is an idempotent no-op. Live chat SSE emits a transient `run` frame containing
`run_id` and `deadline_unix_ms` before completion, so clients have a Stop target.
SSE disconnection still does not request cancellation.

```sh
curl -X POST -H "Authorization: Bearer $AGENT360_EXAMPLE_TOKEN" \
  http://127.0.0.1:8000/v1/runs/ROOT_RUN_ID/cancel

docker compose --profile gtm-agents exec example-gtm-agents-harness \
  gtm-agents start-cli cancel ROOT_RUN_ID
```

SDK callers use `app.cancel_run(id, &verified_caller)`. Direct execution can share
an `ExecutionControl` in `Invocation.control`; clone the handle and call
`cancel()` from the controlling thread. `Invocation::check_control()` lets custom
executors/tasks poll it. Custom tools can override `Tool::invoke_with_context` to
poll the same invocation. The context's control root is assigned by the harness.
Live control/observer handles are excluded from serialization. Persisted
cancellation comes from `cancel_run`, not serialization of a local handle.
The low-level `Runtime::run_with_context` supports local control of legacy
executor runs, while the durable API/CLI cancellation target is a graph root.

## Slack Stop and thinking

The generated manifest subscribes to `agent_session_stopped`, using existing
`chat:write`. Native activity explicitly enters `processing` through
`agents.sessions.setStatus`; free-text tool labels use Slack's compatible status
API. On Stop, the verified transport, installation, linked sender, agent, channel,
thread and pending-work timestamp must match. The first event durably snapshots
its target runs. Retries reuse that snapshot, never targeting a later turn.

Acceptance persists cancellation before acknowledgment; indicator cleanup runs
separately so Slack network latency does not delay event acceptance. Stop clears
thinking and transitions the session to `active`. Success, failure, deadlines and
approval pauses also clear processing. Delayed cleanup from an older request
does not clear a newer request's owned indicator. Known rate limits retain
pending cleanup for maintenance retry. Network ambiguity and unavailable Slack
can still delay visible cleanup; this is not an exactly-once display guarantee.

Terminal cancellation delivers a normal idempotent stopped notice, explicitly
preserving completed actions. Deadlines use a time-limit notice. Stop does not
claim a currently running synchronous effect has already been undone or killed.
No extra data-reading permission is introduced. Apply the generated manifest
to activate the Stop subscription in an existing installed Slack app.

## Interruption limits

Built-in Gemini/OpenAI/Anthropic HTTP waits observe the live control while waiting
for headers and response-body chunks (poll interval about 20 ms). Cancelling
drops the local request future; no automatic retry occurs. This stops local
waiting, not a promise that the vendor stops computing or refunds usage.

The public provider/executor interface remains synchronous. Arbitrary custom
providers, tools, MCP clients and process tasks cannot be forcibly terminated by
this control. Non-cooperative code finishes its in-flight call; the harness checks
again before scheduling more work. Process tasks retain their own process-timeout
behavior. Remote effects that outlive their caller may require reconciliation.

Cancellation requests persist separately from graph snapshots, avoiding a
cancellation writer invalidating a worker's checkpoint revision. Same-process
requests signal active handles promptly. A different process's request is
observed at durable runtime boundaries; prompt in-flight interruption across
processes, distributed leases and hard thread/process preemption are not claimed.
Completion can win a race if success commits before Stop is observed. A stopped
child is propagated to its waiting parent during recovery. Offline tests cover
these boundaries; no paid provider or synthetic Slack call is required.

Official Slack references: [Stop event](https://docs.slack.dev/reference/events/agent_session_stopped/)
and [session status](https://docs.slack.dev/reference/methods/agents.sessions.setStatus/).
