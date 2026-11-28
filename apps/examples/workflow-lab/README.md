# Workflow and recovery lab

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
