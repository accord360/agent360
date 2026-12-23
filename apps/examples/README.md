# Runnable applications

Start with the [SDK quickstart](../../packages/sdk/examples/quickstart.rs).
For the [API migration guide](../../docs/API.md) and offline checks, run
`cargo build --locked --workspace` then `python3 scripts/check-public-api.py`
from the workspace root. The check uses a temporary SQLite database and loopback port.

- [gtm-agents](gtm-agents/README.md): one application root, GTM/HR, typed tool,
  shared message dispatch, local CLI and Web/Slack API startup.
