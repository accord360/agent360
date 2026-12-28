# Studio Axum verification

## Automated checks

- `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` passed. The locked Rust workspace suite covers 578 tests plus 34 ignored cases. One parallel run of `embedded_host` reported that telemetry was already initialized. Both tests passed on serial and parallel retries.
- The `agent360-cli` package built one `agent360` binary. Clap derives the command tree and help for `projects`, `sources` and `studio`. Offline checks covered nested help, repeated project selection, invalid ports, incomplete linked access options and approval codes beginning with a hyphen. The SDK still handles source and project authorization and output. Other CLI tests covered discovery, host grants, safe setup, port conflicts, partial starts, cancellation, timeouts, repeated starts and redacted diagnostics.
- The Rust router and TypeScript client used 44 shared request cases from `apps/studio-api/tests/contract.json`. Additional Rust tests covered origin checks, cookies, project changes, stream lifetime, source review integrity and replay.
- Studio type checking and the production build passed. Bun ran 118 tests with the CLI and SDK source fixtures enabled. Node ran 17 checkout compatibility tests. The opt-in `review_compiled_sources_in_studio` test also passed separately with the GTM application's compiled manifest. The previous JavaScript implementations under `apps/studio-web/tests/migration` are test fixtures. The final Studio image contains the Rust executable and static client, with no Node, Bun or build registry credentials.
- Strict OpenSpec validation passed for the active change and all 65 existing specifications.

## Docker and browser checks

- Generated and launched the GTM stack on unused loopback ports with synthetic credentials. Studio, the harness, PostgreSQL, both isolated connectors, the initialization job and all three Victoria services passed readiness or completion checks. A linked creator grant was confined to a disposable Git branch. The Clap executable repeated setup, start and doctor against the same stack and served Studio and the private connectors in the rebuilt images.
- Signed in and loaded 72 catalog items over the private socket. Public access to the admin capabilities route returned 401. Logout invalidated the browser session. A missing asset returned 404, and invalid callbacks and API paths did not receive the application shell.
- Restarted the disposable harness, connectors and Studio. The generated Studio credential survived. A repeated start reused the Studio container, preserved both generated files and reported healthy services. The separate `scripts/check-compose-persistence.py` check recreated PostgreSQL and the harness and verified the same credential, run, attempts and events.
- Rehearsed rollback by serving the previous Studio image on the disposable stack's port. A deep link and the previous image's authenticated private admin request both returned 200. Restored Axum, authenticated again and reopened the catalog.
- Launched a standalone application and a two-project fixture outside their source trees. Started one selected project and then both. Checked project-specific credentials, private sockets, isolation of sessions and stability of saved selections and volume names.
- Chromium used the same-origin `/api/studio/v1` routes. It inspected the workflow graph, including START, END, branch and step selection, agent and workflow Runs and Tests, evals, private Playground consent and Slack Socket Mode manifest preview. All seven inspected graph nodes had distinct bounds. Cancelling the model prompt made no inference request.
- Approved a local source connection once, rejected replay and browsed the repository and refs. In separate scratch-checkout trials, applied an agent with Web and Slack surfaces and a scheduled workflow with reordered formatting, project and approval steps. Each trial passed `cargo check --locked -p agent360-gtm-agents`. No generated test source was added to the main project.

## Reviewed agent settings and local upgrade

- Validated ordinary, discovery-only and linked configurations for both `gtm-agents` and `full` with the root Compose file. Removed both Studio overlay files. Verified that settings access on the selected branch leaves the separate creation grant unchanged.
- Used a disposable settings-only checkout to review and apply a new HR display name, model, visibility and three-call limit. Rebuilt the harness and verified the new settings and the unchanged GTM agent. A second review could restore the eight-call source limit. Chromium rejected nine. The running provider ceiling remains independent.
- Rebuilt the existing local full stack using the same Compose project and volumes. Confirmed the PostgreSQL cluster identity, retained runs, Slack bot identity and persisted owner mapping. The identity check sent no Slack message.
- Opened HR and GTM in Chromium on the upgraded stack, reviewed generated Rust and defaults, and cancelled without modifying the project. To repeat this check with the script below, use a settings grant and set `AGENT360_TEST_SETTINGS=preview`.

## Repeat the browser smoke check

Use a fresh local GTM fixture with the creator grant and Playwright Chromium installed. Set `AGENT360_TEST_STUDIO_TOKEN` privately to its Studio token. If the Playwright module or Chromium binary is installed outside the normal lookup paths, set `PLAYWRIGHT_MODULE` or `CHROMIUM_PATH`. Supply the fixture's loopback Studio origin, for example

```sh
node apps/studio-web/tests/axum-browser.mjs http://127.0.0.1:3100
```

The script stops at source review, dismisses model consent and blocks requests to other origins.

## Scope and limitations

The default GTM harness returned 404 for the optional runtime schedules API. The gateway preserves that response. Schedule request mapping was verified against a fixture. Live GitHub authorization, Slack delivery and paid model inference were excluded. The upgrade check covered a local installation. Reuse the same Compose project and volumes when recreating its configured services.
