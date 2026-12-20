# Workflow and recovery lab

[The quote and loop host](src/main.rs) uses WorkflowBuilder and ApplicationBuilder.
The first step is the entry point. Explicit transitions preserve branch and join
semantics. Inspection and approval use the caller-scoped run handle. Run each
command below against the same SQLite file to exercise restart. Remove only
the demo database you created after the final inspection. No API token is needed.

A separate SDK application demonstrates a packaged Python pricing function and
Rust budget branch in parallel, a named join, persisted approval, and a custom
bounded loop. SQLite keeps inputs, outputs, decisions and each attempt inspectable.
It performs no external side effect.

From the repository root, use a new database path:

```sh
cargo run -p agent360-workflow-lab --locked -- run /tmp/quote-demo.sqlite
cargo run -p agent360-workflow-lab --locked -- inspect /tmp/quote-demo.sqlite
cargo run -p agent360-workflow-lab --locked -- approve /tmp/quote-demo.sqlite
cargo run -p agent360-workflow-lab --locked -- resume /tmp/quote-demo.sqlite
cargo run -p agent360-workflow-lab --locked -- loop /tmp/quote-demo.sqlite
```

`run` stops with `waiting_for_approval` after saving both branch outputs and the
pending finalize action. `approve` in a new process resumes without repeating the
finished Python/Rust branches. The quote is USD 750 against USD 1200 budget.
`resume` after success uses saved outputs; `loop` increments 0 to 3 with an explicit
route and a four-step bound. JSON output includes concrete per-attempt history.
The fixed run IDs are intentional for replay; use a fresh database for a fresh run.

The interpreter is pinned to `/usr/bin/python3`, version `3.9.6`, for the local
macOS fixture. Other environments must explicitly configure **both**
`AGENT360_PYTHON` (absolute executable path) and `AGENT360_PYTHON_VERSION` (exact
version). The packaged function has no third-party dependencies; its requirements
lock is standard-library only. Version mismatch fails the step. Separate-process
execution and timeout are not a security sandbox. Only trusted packaged code is
supported. Runtime tests separately prove reconciliation/idempotent-effect limits.

## Environment template

Copy [`.env.example`](.env.example) to `.env` in this application folder and edit
it. Neither application automatically loads dotenv files. From the repository
root, export the file into your current shell before running the commands above:

```sh
cp apps/examples/workflow-lab/.env.example apps/examples/workflow-lab/.env
set -a
. apps/examples/workflow-lab/.env
set +a
```

`.env` is ignored by Git; the template contains no real credentials. Shell loading
executes the file, so use a file you trust.

## Scheduled digest harness (no Python or credentials)

```sh
cargo run -p agent360-workflow-lab --locked -- digest /tmp/agent360-digest.sqlite
cargo run -p agent360-workflow-lab --locked -- digest-inspect /tmp/agent360-digest.sqlite
cargo run -p agent360-workflow-lab --locked -- digest-retry /tmp/agent360-digest.sqlite
```

A simulated daily UTC tick starts a basic summary workflow and three delivery
children. Deliveries are local captures. Bob fails once; the retry command retries
only that child and completes the join, without resending successful siblings.
This does not start a timer or send Slack/email messages. See
[the harness guide](../../../docs/FANOUT.md) for recovery, authorization and limits.
