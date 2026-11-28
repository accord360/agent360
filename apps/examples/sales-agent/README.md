# Offline sales application

This standalone application builds one public `Agent360Harness` from explicit
`HarnessConfig`: Sales and HR agents, two workflows, one shared user-message
trigger, a sales webhook, Web/Slack surfaces, tools/providers and a shared store.
Sales uses a scripted provider and typed `qualify_lead` tool: 30 Acme seats at
USD 25/month fit a USD 1200 budget. No live model, outreach or credentials are used.

Run from the repository root:

```sh
cargo run -p agent360-sales-agent --bin sales-agent --locked
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli help
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli list agents
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli agent sales 'Qualify Acme'
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli message sales cli-1 thread-1 'Qualify Acme'
```

No mode runs direct invocation, the optional independent sales-note executor, Sales
Web/Slack through the same workflow, and HR through its separate target binding.
Providers/tools are configured per agent and shared with `Arc`. The root owns
registration and shared runtime/store; authentication stays at the trusted adapter.

To inspect across terminal processes, enable the supplied SQLite store:

```sh
AGENT360_EXAMPLE_DB=/tmp/sales.sqlite cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli workflow sales-flow quote-1 '"Qualify Acme"'
AGENT360_EXAMPLE_DB=/tmp/sales.sqlite cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli inspect quote-1
```

## Start the API

```sh
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-api 127.0.0.1:3600
```

This calls `app.start_api(ApiConfig)` and listens on port **3600**, with local Web
and explicitly mock Slack ingress. Default local bearer token: `agent360-local-demo`.
Set `AGENT360_EXAMPLE_TOKEN` to change it; a non-loopback bind requires an explicit
token. This example maps that verified token to `demo-owner`; production apps must
supply their own authentication and verified identity binding.

```sh
curl http://127.0.0.1:3600/health
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"web-1","thread":"browser-1","content":"Qualify Acme"}' \
  http://127.0.0.1:3600/v1/agents/sales/chat
curl -N -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"stream-1","thread":"browser-1","content":"Qualify Acme"}' \
  http://127.0.0.1:3600/v1/agents/sales/chat/stream
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"hook-1","payload":"Qualify Acme"}' \
  http://127.0.0.1:3600/v1/webhooks/sales-webhook
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"type":"event_callback","team_id":"demo-team","event_id":"slack-1","event":{"type":"message","user":"demo-user","channel":"demo-channel","ts":"1.0","text":"Qualify Acme"}}' \
  http://127.0.0.1:3600/v1/slack/slack/agents/sales/events
```

The fixture acknowledges queued delivery. Reusing the same event ID and payload
returns the original execution. The fixture uses a local reply sink.

### Generate the Slack app manifest

Fetch `GET /v1/agents/{agent}/slack/manifest` using the API bearer token. To
generate the Sales manifest before creating its Slack app, start a local API
with Slack manifest preview enabled:

```sh
cargo run -p agent360-sales-agent --locked -- start-api 127.0.0.1:3602 \
  --slack-manifest-mode socket
```

```sh
curl --fail --silent \
  -H "Authorization: Bearer ${AGENT360_EXAMPLE_TOKEN:-agent360-local-demo}" \
  http://127.0.0.1:3602/v1/agents/sales/slack/manifest
```

For an HTTP Events manifest, pass `--slack-manifest-mode http` and export
`AGENT360_SLACK_SALES_DEMO__SALES_PUBLIC_BASE_URL` as the public HTTPS origin.
The response includes both callback URLs and can be pasted into Slack's app
manifest editor. Socket Mode has no public callback URLs. Both manifests grant
the minimum permissions for bot direct messages and replies. Live Slack
credentials are separate from the manifest.

### Dedicated Slack test installation

Run these modes directly with Cargo. Start with a dedicated Slack workspace, bot
installation and test channel or DM. Give the bot `chat:write` and the event
subscription permissions for the conversation you test. Add the bot to the
channel if needed. Copy the [root template](../../../.env.example) to the root
`.env` if you do not already have one. Fill in the variables for one mode and
export them in the shell that will start Cargo. The executable reads the process
environment.

```sh
test -f .env || cp .env.example .env
set -a
. ./.env
set +a
```

Set `AGENT360_EXAMPLE_DB` to a SQLite path and supply the installation's
`AGENT360_SLACK_SALES_DEMO__SALES_BOT_TOKEN`. The adapter discovers the workspace from the authenticated bot
token and uses that token to send replies to the original thread.

As the local demo operator, verify the Slack member belongs to that workspace
and is authorized to act as the demo owner. Link that member once using the
same SQLite path the app will use:

```sh
cargo run -p agent360-sales-agent --locked -- link-slack-user U_EXAMPLE
```

Use the verified member ID in place of `U_EXAMPLE`. This local admin command
grants that member the example's `demo-owner` permissions and persists the link.
At runtime, the adapter reads the sender from an authenticated Slack delivery
and resolves the stored workspace-scoped link. Unlinked senders cannot dispatch
a workflow or approve it. A larger application can manage its own user links
through `bind_surface_user`.

- **HTTP Events** uses `--slack-mode http` and `AGENT360_SLACK_SALES_DEMO__SALES_SIGNING_SECRET`. Configure
  the Slack Events request URL at `/v1/slack/slack/agents/sales/events` and the
  interactivity URL at `/v1/slack/slack/interactivity` on your reachable HTTPS
  endpoint. Slack's URL challenge verifies the signed Events endpoint.
- **Socket Mode** uses `--slack-mode socket` and an app-level `AGENT360_SLACK_SALES_DEMO__SALES_APP_TOKEN`
  with `connections:write`. Enable Socket Mode, event subscriptions and
  interactivity on the Slack app. The Rust client connects over outbound TLS.

For HTTP Events, you can use ngrok to provide the HTTPS endpoint while the sales
app listens on loopback. Start the app and tunnel in separate shells from the
repository root. Export the Slack settings in the app's shell first.

```sh
cargo run -p agent360-sales-agent --locked -- start-api 127.0.0.1:3601 \
  --slack-mode http --require-sales-approval
```

```sh
ngrok http http://127.0.0.1:3601 --inspect=false \
  --traffic-policy-file apps/examples/sales-agent/ngrok-slack-policy.yml
```

Append the two callback paths above to the HTTPS URL printed by ngrok. The
[traffic policy](ngrok-slack-policy.yml) forwards only those two HTTPS POST
routes. The Rust app verifies Slack signatures before accepting a callback.

For an approval exercise, add `--require-sales-approval` and use a fresh SQLite
path for that workflow version. Link the test member in that database before
starting the app. The configured reviewer is the local demo owner. Send the same test message into each mode in turn, confirm the bot
posts approval buttons in the thread, approve with the mapped user, and confirm
there is one final reply. Replay the same delivery and approve again to verify
the workflow and reply do not repeat. For Socket Mode, interrupt the connection
without shutting down the API, then restore it and repeat the message test after
reconnect. Keep this credentialed check separate from workspace tests.

```sh
cargo run -p agent360-sales-agent --locked -- start-api 127.0.0.1:3601 \
  --slack-mode socket --require-sales-approval
```

The local tests use protocol fixtures. Verification against a dedicated live
Slack installation is still pending.

Each independently connected agent has its own Slack app and environment prefix.
The example's HR agent stays Web-only. To attach another Slack app, register a
distinct Slack surface and add an agent connection. The API adapter resolves
credentials during harness startup. Each connected agent has its own manifest,
callback route and reply credentials.

SSE carries committed execution events with replay cursors, not model tokens.
Direct Cargo runs use in-memory state unless configured for SQLite or PostgreSQL. Workflow/approval details
and payloads belong in authorized storage; default telemetry excludes them.

## Compose

Run these commands from the repository root. Compose reads the root `.env`.

```sh
test -f .env || cp .env.example .env
docker compose up --build -d --wait
curl --fail http://127.0.0.1:3600/health
```

This starts the current Rust Sales API and its PostgreSQL database. The API
waits for PostgreSQL, stores runs and Slack links in a named volume, and
publishes its HTTP port on loopback. PostgreSQL has no published host port.
The default API token is `agent360-local-demo-only` for offline development.
If port 3600 is already occupied by an older stack, set
`AGENT360_SALES_API_PORT=3602` in your root `.env` or on the startup command.

The current root project is `agent360-rust`. The earlier Sales Agent backend,
Nginx frontend, and their database belong to another Compose setup whose
definition is absent from this checkout. The Rust project uses its own
database volume. Existing data remains available in the earlier stack and is
outside this example's automatic migration.

| Optional service or mode | Run it |
| --- | --- |
| Offline one-shot demo | `docker compose run --build --rm example-sales-agent` |
| Credential-free Socket manifest | Set `AGENT360_SALES_SLACK_MODE=off` and `AGENT360_EXAMPLE_SLACK_MANIFEST_MODE=socket`, then run `docker compose up -d --wait`. |
| Credential-free HTTP manifest | Set `AGENT360_SALES_SLACK_MODE=off`, `AGENT360_EXAMPLE_SLACK_MANIFEST_MODE=http` and the Sales public HTTPS origin, then run `docker compose up -d --wait`. |
| Live Slack Socket Mode | Set `AGENT360_SALES_SLACK_MODE=socket` and configure the Sales bot and app tokens. Run `docker compose up -d --wait`. |
| Signed HTTP with ngrok | Set `AGENT360_SALES_SLACK_MODE=http`, configure the Sales bot token and signing secret, and supply the ngrok auth token and HTTPS origin. Run `docker compose --profile slack-tunnel up -d --wait`. |

Fetch the manifest at `/v1/agents/sales/slack/manifest` using the configured API
bearer token. Clear the preview selector before switching to a different live mode.
The tunnel allows only the Sales Slack Events and interactivity
POST paths. Its startup gate requires real HTTP mode and an HTTPS origin.
If a host ngrok session already owns that hostname, use the host session or
stop it before starting the Compose tunnel. Use the same public origin in the
Sales manifest and the Slack app. The profile turns off ngrok request inspection.

Link a verified member through the same database before using Slack. Run
`docker compose run --rm example-sales-api link-slack-user U_EXAMPLE` with the
verified member ID. Set `AGENT360_EXAMPLE_REQUIRE_SALES_APPROVAL=true` for the
approval workflow variant. Use a fresh development database for a different
workflow release.

Compose passes only the declared Sales integration settings, and gives the
ngrok token only to the ngrok service. Local Docker administrators can inspect
container environment values. Keep credentials in the untracked root `.env`.
SQLite remains available for direct Cargo runs.

Use `docker compose stop` to stop the current default services and retain their
containers and volume. If the tunnel is active, use
`docker compose --profile slack-tunnel stop` to include it.

## Environment template

For direct Cargo runs, copy the [app template](.env.example) to `.env` in this
application folder and export it in your shell. The executable reads the process
environment. Compose reads the separate root `.env` automatically.

```sh
test -f apps/examples/sales-agent/.env || cp apps/examples/sales-agent/.env.example apps/examples/sales-agent/.env
set -a
. apps/examples/sales-agent/.env
set +a
```

`.env` is ignored by Git; the template contains no real credentials. Shell loading
executes the file, so use a file you trust.
