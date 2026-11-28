# Acceptance evidence — 2026-11-29

## Architecture and local behavior

The final public API is Application, ApplicationConfig and AgentLoop. Adapters own
bootstrap/incoming API+CLI/outgoing integrations; SDK exposes those APIs. Agents
own their policy; no separate policy list/map exists. Central bootstrap enables
channels and policies grant per-agent permission. All macro implementations are in
packages/macros. Workspace checks/lint/tests and dependency-direction inspection
passed. Authoring includes invalid-provider/missing-argument compile-fail coverage.

## Compose persistence

The finalized GTM agents image was tested in an isolated Compose project with its
own port/network and retained PostgreSQL volume. A harmless tracked fixture run
was created, both API and DB containers were force-recreated, both IDs changed,
and the entire run snapshot remained identical. Isolated containers/networks were
removed without deleting the volume; the working live stack was untouched.

Reproduce using a locally built image:

```sh
docker build -t agent360-acceptance-current -f apps/examples/gtm-agents/Dockerfile .
python3 scripts/check-compose-persistence.py --image agent360-acceptance-current
```

The script never loads the real .env or Slack credentials and never removes a
volume. Its synthetic run is direct workflow execution and sends no Slack reply.

The opt-in PostgreSQL test `postgres_reopen_users_memory_and_approval_continuation`
also passed against that isolated volume with a temporary loopback-only database
container. It exercised persisted users, memory, approval and reopen behavior. The
temporary container was stopped and its data volume retained.

## Slack evidence and exact remaining acceptance

The existing current HTTP deployment accepted three real user events after the
user-confirmed member was linked through the supported command. Matching workflows
succeeded and each GTM-authored reply was marked sent after Slack returned success.
The configured public HTTP URL challenge, bot authentication and required scopes
also passed. No assistant-generated Slack test message/reply was sent.

Local tests cover signatures, replay, challenge, scoped routes, duplicate logical
events, approval authorization, Socket acknowledgment/reconnect/redelivery,
outbound rate limits and uncertain-send reconciliation. These are fixtures.

Still unproved: live HTTP interactive approval; live Socket Mode messages,
interactive approval/replies; live Socket reconnect and redelivery. These require
user-assisted interaction and a dedicated configured Slack test installation with
Socket credentials and permission to exercise it. Task 5.5 remains unchecked;
no fixture result substitutes for it. The later user-requested Socket Mode setup
and its narrower connection evidence are recorded below.

## Local observability and Socket readiness

The user subsequently selected Socket Mode while retaining ngrok. The tunnel
preflight now accepts HTTP or Socket Mode with a validated HTTPS origin; its
restricted traffic policy remains unchanged. The current API was rebuilt and
recreated alone. PostgreSQL and ngrok container IDs and the existing member's
canonical identity link were verified unchanged.

Live logs confirmed one Socket client, a successful secure WebSocket handshake
and Slack's `hello` message. Authenticated `/v1/metrics` returned one active Slack
connection; an unauthenticated scrape returned 401. A scan of captured API logs
found none of the configured credential values. This establishes connection
readiness, not live event, approval or reply delivery. No Slack test message was sent.

Local text/JSON logs, correlated spans and bounded operation count/latency/in-flight,
retry and connection metrics cover implemented startup, transport, execution,
identity, storage and delivery boundaries. The examples initialize stderr logging;
libraries retain caller-owned subscribers and optional telemetry sinks. No remote
exporter is enabled. See APPLICATION.md for configuration and precise limits.

Formatting, strict workspace Clippy, workspace tests, the echo demo and all twelve
strict OpenSpec validation items passed. The workspace test run retained its one
ignored opt-in PostgreSQL test; the earlier isolated PostgreSQL evidence above is
separate. New tests cover secret-safe lifecycle/error logs, async/blocking trace
propagation, metrics authentication, bounded labels and internal-header spoofing.

## Scope limits

SQL adapters and container recreation do not establish production failover or
arbitrary exactly-once effects. Real model providers, model-token streaming,
cancellation and GPUI remain deferred. Renamed app/graph records are not silently
migrated; existing user data and credential values remain preserved.
