# Echo application

[The demo](src/main.rs) uses AgentBuilder and #[tool(args)]. For just the
stateless prompt run `cargo run --locked -p agent360-sdk --example quickstart`.
Use the demo command below to inspect the recorded run. Stop the API with Ctrl-C.

A credential-free fixture provider and typed echo tool, launched through the SDK.
SDK bootstrap selects terminal or API mode; adapters supply transport hosting; this application
owns only its agent definition and demo output. Records default to in-memory
storage and disappear when the process exits.

```sh
cargo run -p agent360-echo-agent --bin agent360 --locked -- demo "Hello, Agent360"
cargo run -p agent360-echo-agent --bin agent360 --locked -- start-cli agents list
cargo run -p agent360-echo-agent --bin agent360 --locked -- start-cli agents prompt demo hello
cargo run -p agent360-echo-agent --bin agent360 --locked -- start-api
```

The demo retains the fixed `demo-1` run ID and JSON snapshot, including lifecycle
events. With no arguments it runs the default demo. Use `--help` for launch modes.
The loopback API demo bearer token is `echo-demo-token`; non-loopback launch
requires an explicit `AGENT360_TOKEN`. This example has no chat-triggered workflows, so its
API demonstrates run/component inspection rather than chat dispatch. Use the
gtm-agents example for chat and Slack integrations.

The integration tests preserve local execution, failed tool validation, shared
application state, graph features and subprocess demo coverage from the removed
standalone CLI. HTTP/SSE and Slack integration tests live in adapters.
