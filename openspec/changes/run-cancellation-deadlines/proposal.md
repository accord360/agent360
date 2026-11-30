## Why
Runs need bounded execution and a trustworthy Stop action. Existing cancellation
status is not an execution control and Slack loading cannot currently be stopped.

## What Changes
- Common invocation/model execution control, absolute deadlines and typed stop reasons.
- Durable authorized root-run cancellation requests; cancellation is terminal on
  observation and does not erase committed outputs or restart on recovery.
- Checks before model/tool/graph work, across nested and parallel work; built-in
  HTTP model waits become interruptible without changing the common sync interface.
- Authenticated API and CLI cancellation, early SSE run identifiers, runtime
  timeout settings, and verified Slack native Stop event handling/cleanup.
- Update generated Slack manifest and installed app; test entirely offline.

## Capabilities
### New Capabilities
- `run-control`: Durable root cancellation, absolute deadlines and surface Stop integration.
### Modified Capabilities
None. Existing execution/history contracts gain additive control data.

## Impact
Core, runtime, application, providers, adapters, SDK and their callers/tests/docs.
No rollback of completed effects; synchronous custom code remains cooperative.
No distributed worker lease guarantee or claim that aborting client HTTP cancels
provider-side billing/work. Existing deployment and credentials are preserved.
