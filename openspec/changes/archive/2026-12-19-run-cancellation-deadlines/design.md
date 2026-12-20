## Design

Invocation persists an absolute UNIX-millisecond deadline and control root, and
has a live shared cancellation handle skipped by serialization. ModelRequest
carries the same optional live handle. A root inherits the earliest deadline;
resuming/replaying cannot extend it. Runtime default timeout is 120 seconds,
configurable or disabled explicitly; SDK callers can supply an earlier deadline.
Nested and parallel work share root control. Cancellation APIs target root runs
and require the owning caller (operators may cancel according to app policy).

Requests are CAS-created in a separate application-scoped cancellation namespace,
not a concurrent edit of the running graph checkpoint. Same-process requests
also signal its shared live handle. Runtime checks durable requests at boundaries;
cross-process interruption of already-running custom code is not guaranteed.
Queued/paused work is finalized by recovery; expired approvals must not resume.
Cancelled runs are immutable terminal results, with distinct cancelled/deadline
stop reasons. Cancellation racing with completion wins only if observed before
terminal success is checkpointed. Completed step outputs/attempts and tool history
remain recorded; a running synchronous side effect must finish/reconcile, never
be represented as undone. Deadline is a scheduling/transport bound, not forced
thread termination.

Built-in providers retain synchronous ModelProvider but use an adapter-owned
async HTTP request driven by a small runtime. Dropping its future stops local
waiting on cancellation/deadline, including body reads; custom providers must
observe the common control or are checked before/after return. Tool/executor
checks are cooperative. No provider-specific fields leak into core.

POST /v1/runs/{run}/cancel and CLI cancel authorize before durable request. SSE
emits a transient run frame containing run ID so clients can stop a live request.
SDK Invocation deadlines apply to direct calls; RuntimeSettings timeout bounds
workflow/chat roots. Slack agent_session_stopped requires verified transport,
installation, linked user and exact pending work channel/thread/agent/caller.
Deduplicate stop events by event ID and snapshot matching run IDs so retries
cannot cancel later turns. Clear thinking immediately without claiming active
side effects have already stopped; terminal cancellation delivers a truthful
notice via normal durable delivery. Session lifecycle processing/active uses
agents.sessions.setStatus so Slack renders Stop; safe free-text phase labels may
continue through the supported compatibility endpoint.

Official references checked November 30, 2026:
https://docs.slack.dev/reference/events/agent_session_stopped/
https://docs.slack.dev/reference/methods/agents.sessions.setStatus/

## Verification
Offline barriers/counters verify cancellation before work, during model HTTP/body
waits, between tools/branches, paused approvals, restart/deadline persistence,
owner isolation, duplicate stop and races. Protocol fixtures prove thinking
cleanup and manifest subscriptions. No paid inference or unsolicited Slack test.
