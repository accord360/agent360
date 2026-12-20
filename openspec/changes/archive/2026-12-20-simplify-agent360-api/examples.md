# Runnable API examples

- [Standalone prompt with a named tool](../../../packages/sdk/examples/quickstart.rs)
- [Typed pricing, short-term chats and persistent scoped memory](../../../packages/sdk/tests/facade.rs)
- [GTM model and policy configuration](../../../apps/examples/gtm-agents/src/application.rs)
- [Workflow declarations and review](../../../apps/examples/workflow-lab/src/main.rs)
- [Authenticated HTTP and terminal walkthrough](../../../apps/examples/gtm-agents/README.md)
- [Compatibility and configuration reference](../../../docs/API.md)

Run `cargo run --locked -p agent360-sdk --example quickstart` and
`cargo test --locked -p agent360-sdk --test facade`. Build the workspace
and run `python3 scripts/check-public-api.py` for the offline walkthrough.

## Operation mapping

CLI examples below omit the host's start-cli prefix. Legacy forms remain valid.
A dash denotes an interface where this change introduces no equivalent.

| Operation | Preferred CLI | Legacy CLI | HTTP under /v1 |
| --- | --- | --- | --- |
| Direct prompt | agents prompt KEY TEXT | agent KEY TEXT | — |
| Scoped chat | agents chat KEY TEXT --event ID --thread THREAD | message KEY ID THREAD TEXT | POST /agents/{agent}/chat |
| Start workflow | workflows run KEY ID JSON | workflow KEY ID JSON | — |
| Inspect | runs inspect ID | inspect ID | GET /runs/{run} |
| Cancel | runs cancel ID | cancel ID | POST /runs/{run}/cancel |
| Review | runs approve ID STEP allow | approve ID STEP allow | — |
| Children | runs children ID | children ID | GET /runs/{run}/children |
| Retry child | runs retry-child ID CHILD | retry-child ID CHILD | POST /runs/{run}/children/{child}/retry |

## Workflow Lab and Echo terminal compatibility

Keep the current example binaries and preserve their specialized commands.
Exercise the following after migrating the host and workflow declarations.

```sh
cargo run -p agent360-echo-agent --bin agent360 --locked -- demo "Hello, Agent360"
db="$(mktemp -d)/quote.sqlite"
cargo run -p agent360-workflow-lab --locked -- run "$db"
cargo run -p agent360-workflow-lab --locked -- inspect "$db"
cargo run -p agent360-workflow-lab --locked -- approve "$db"
cargo run -p agent360-workflow-lab --locked -- resume "$db"
```

Expect the lab to pause for review and resume from the stored branch outputs.
Use the GTM walkthrough above for JSON inspection.
