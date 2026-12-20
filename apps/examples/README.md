# Runnable applications

Start with the [SDK quickstart](../../packages/sdk/examples/quickstart.rs).
For the [API migration guide](../../docs/API.md) and offline checks, run
`cargo build --locked --workspace` then `python3 scripts/check-public-api.py`
from the workspace root. The check uses a temporary SQLite database and loopback port.

Each folder is a standalone Cargo workspace member:

- [echo-agent](echo-agent/README.md): credential-free echo demo, annotated tool/agent
  and CLI/API launch.
- [gtm-agents](gtm-agents/README.md): one application root, GTM/HR, typed tool,
  shared message dispatch, local CLI and Web/Slack API startup.
- [workflow-lab](workflow-lab/README.md): Python/Rust parallel graph, named join,
  bounded loop, SQLite approval and restart inspection.
