# GTM agents

GTM Bot helps engineering teams evaluate **Agent360**. Start in Studio’s GTM Bot Playground, web chat or a linked Slack thread. Ask about the problem first, then try a follow-up in the same thread.

> We run Rust services. When an import fails halfway through, we repeat work. How would we pilot Agent360?
>
> Draft a follow-up for our engineering lead with a go/no-go criterion.

The [sales brief](src/agent360_src/agents/prompts/gtm.md) grounds answers in the Rust SDK, runtime and Studio. The [pilot planner](src/agent360_src/tools/plan_agent360_pilot.rs) pairs the problem with an experiment and a measurable outcome. It checks Rust readiness and covers recovery, approval gates, debugging and Slack intake. Plans are proposals. The bot can draft an email but cannot send it or book a meeting. There is no approved Agent360 price list in this project.

## Verify the live sales conversation

With Gemini, PostgreSQL and VictoriaTraces configured in the local full Compose profile, run this opt-in check from the repository root.

```sh
python3 apps/examples/gtm-agents/tests/live_gtm.py --live --show-replies
```

It sends four synthetic web turns to the local GTM harness. These create stored runs and can incur Gemini charges. The check uses unique threads, reads each run's trace mapping from local PostgreSQL and uses the repository VictoriaTraces helper to verify provider requests and responses. It checks the pilot tool result, a follow-up that retains the workflow name, and a separate team that cannot use Rust. Review the printed replies for accuracy and tone. The check sends no Slack messages. Omit `--show-replies` to print only status and identifiers.

## Run without Docker

[GTM Agents](src/agent360_src/project.rs) uses the typed SDK project builder. Run `cargo test --locked -p agent360-gtm-agents` for deterministic tests without credentials. For live HTTP and CLI chat, export `GEMINI_API_KEY` in your shell. Requests go to Gemini and may incur charges. To exercise both paths, use a
clean shell without Slack or PostgreSQL settings. Run from the repository root.

```sh
cargo build --locked -p agent360-gtm-agents
: "${GEMINI_API_KEY:?Export GEMINI_API_KEY before starting GTM}"
export AGENT360_EXAMPLE_TOKEN=local-fixture-token
demo_dir="$(mktemp -d)"
export AGENT360_EXAMPLE_DB="$demo_dir/gtm.sqlite"
target/debug/gtm-agents start-api 127.0.0.1:3611 &
server=$!
```

After startup, in the same shell run

```sh
url=http://127.0.0.1:3611/v1/agents/gtm/chat
auth="Authorization: Bearer $AGENT360_EXAMPLE_TOKEN"
curl -fsS "$url" -H "$auth" -H 'Content-Type: application/json' \
  -d '{"content":"We use Rust. How can we pilot Agent360 to resume interrupted imports?"}' > "$demo_dir/chat.json"
cat "$demo_dir/chat.json"
run_id=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["run_id"])' < "$demo_dir/chat.json")
target/debug/gtm-agents start-cli runs inspect "$run_id" --json
target/debug/gtm-agents start-cli agents chat gtm "How can we pilot Agent360 for approval gates in our Rust service?" --event evt-1 --thread sales --json
```

The first response has this shape with generated identifiers and abbreviated content.

```json
{"event_id":"…","thread":"…","conversation":"…","run_id":"…","status":"succeeded","content":{"text":"…","a2ui":[{"createSurface":"…"}]}}
```

Look for a pilot experiment with an observable pass condition. Repeat the last command to replay the same run.
Use a fresh event ID with the same thread for a follow-up. HTTP accepts the
same explicit event_id, thread and content fields for retries and returns the
full dispatch record. Stop the API and clean up in the same shell.

```sh
kill "$server"
wait "$server"
rm -f "$demo_dir/chat.json" "$demo_dir/gtm.sqlite" "$demo_dir/gtm.sqlite-wal" "$demo_dir/gtm.sqlite-shm"
rmdir "$demo_dir"
unset AGENT360_EXAMPLE_DB AGENT360_EXAMPLE_TOKEN AGENT360_EXAMPLE_MODEL_PROVIDER
```

## Standalone demos

The example declares GTM and HR, eight active workflows and an optional
report. The SDK starts it through `agent360_sdk::launch!();`.
Register custom components and all project settings in project.rs. The SDK owns startup, defaults and wiring.

For a direct loopback API, set `AGENT360_EXAMPLE_STUDIO_TOKEN` in the ignored
repository-root `.env`, restart the API and copy the value into Studio.
An exported token takes precedence. No other credentials are automatically
imported from this file. See [Studio setup](../../../docs/STUDIO.md).
Cargo and Compose use live Gemini for GTM and HR. The demo performs no outreach.

Run from the repository root:

```sh
cargo run -p agent360-gtm-agents --bin gtm-agents --locked
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli help
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli agents list
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli agents prompt gtm 'What does Agent360 do?'
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli agents chat gtm 'Can Agent360 help us debug intermittent failures?' --event cli-1 --thread thread-1
```

Running without arguments exercises direct invocation, the optional independent gtm-note executor, GTM
Web/Slack through the same workflow, and HR through its separately selected workflow.
Policy, providers and tools are configured per agent and shared with `Arc`. The root owns
registration and shared runtime/store; authentication stays at the trusted adapter.

To inspect across terminal processes, enable the supplied SQLite store:

```sh
AGENT360_EXAMPLE_DB=/tmp/gtm-agents.sqlite cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli workflows run gtm-flow quote-1 '"What is Agent360?"'
AGENT360_EXAMPLE_DB=/tmp/gtm-agents.sqlite cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli runs inspect quote-1
```

## Low-cost Gemini configuration

GTM and HR both select the [flash-lite profile](src/agent360_src/model_profiles/flash_lite.rs).
Cargo and Compose default to `gemini-3.5-flash-lite`. The approved alternative is
`flash`. Set `AGENT360_EXAMPLE_MODEL` to override the primary model. Model calls
can incur charges. Check the [provider pricing](https://ai.google.dev/gemini-api/docs/pricing)
and availability for your account.

Set your key in a private exported environment or gitignored `.env`. For a direct
Cargo invocation, select Gemini explicitly:

```sh
export AGENT360_EXAMPLE_MODEL_PROVIDER=gemini
# Set GEMINI_API_KEY privately to your Gemini Developer API key.
cargo run -p agent360-gtm-agents --locked -- start-cli agents prompt gtm 'How can Agent360 help us trace skipped workflow steps?'
```

`AGENT360_EXAMPLE_MODEL` overrides the Gemini model ID. The default Flash-Lite
model uses **minimal thinking**, at most **1,024 output tokens per completion**,
and **four model calls per invocation**. No reasoning effort or numeric thinking
budget is forced. Model overrides retain their native thinking defaults because
not every model accepts minimal. These are output/call bounds, not a monetary
budget or guarantee of total token spend.

Remove old `AGENT360_EXAMPLE_MODEL_PROVIDER=fixture` settings. Normal startup
rejects fixture selection or a missing or blank key. Source inspection and
tests need no credentials. The root .env fallback only loads the Studio token.
The sales model cannot call the seat calculator. A company name, team size and budget are context for discovery.

## Separate SDK demo of typed qualification and optional batches

Use the explicit direct command below to exercise a local example calculator. Its output has no bearing on Agent360 pricing or fit.

```text
/qualify-json {"company":"Example","seats":12,"monthly_budget_usd":400}
```

The tool calculates USD 300 per month for this lead. Ordinary chat still uses the selected Flash-Lite profile. HR has no qualification tool.

The optional Cargo feature `code-mode` lets GTM assemble up to eight explicitly supplied leads into a bounded program. Each call uses the same qualification handler. The model cannot invent batch arguments. The command accepts a JSON array.

```text
/qualify-batch [{"company":"Example","seats":12,"monthly_budget_usd":400},{"company":"Second","seats":20,"monthly_budget_usd":550}]
```

Run the example offline from the repository root.

```sh
cargo test --locked -p agent360-gtm-agents --features code-mode --bin gtm-agents typed_qualification_and_batch_scope
```

Build and generate Studio bindings with the same features as the deployed binary. Restore the default index with `cargo run --locked -p agent360-gtm-agents -- generate-sources` when returning to the default build. The SDK [agent execution guide](../../../docs/AGENT_EXECUTION.md) covers typed formatting, human questions and the isolated TypeScript frontend.

## Application layout

Start at [project.rs](src/agent360_src/project.rs). The harness builds this
`Project` for inspection and live runs. Register new definitions there.
[main.rs](src/main.rs) invokes `agent360_sdk::launch!()`. The SDK
derives modules from the inventory imports, dispatches source commands, checks
the selected workspace and runs the configured host. The project declaration
supplies this example's provider, credential references, local operator and
private Studio settings. [Inspection](src/agent360_src/integrations/inspection.rs) resolves
model metadata without credentials or simulated inference.
[Observability](src/agent360_src/observability/gtm_signals.rs)
selects the optional private export policy. Agent settings own the shared
model-call limits and Studio examples. Channel settings own inbound messages.
The four inline pairs are the only workflow destinations in the inventory.

Each non-prompt file in [agents](src/agent360_src/agents/) exports an agent.
[GTM](src/agent360_src/agents/gtm.rs) selects Web and Slack, thread-scoped
history, pilot planning and the separate calculator demo.
[HR](src/agent360_src/agents/hr.rs) selects Web alone and has no lead tool.
Each agent attaches its own policy with `.bind_memory(...)`. The SDK includes
the policy when the project selects the agent.
[GTM memory](src/agent360_src/memory/gtm_memory.rs) and
[HR memory](src/agent360_src/memory/hr_memory.rs) each select the last eight
authorized messages. Changing the bound in one module leaves the other
independent. GTM additionally requires a verified private thread for history.
Neither policy opts into persistent writes, working facts or embeddings.
[Prompt files](src/agent360_src/agents/prompts/) remain the editable text.

| Source | Responsibility |
| --- | --- |
| [model profiles](src/agent360_src/model_profiles/defaults.rs) | Provider profiles, model options and allowed alternatives |
| [processors](src/agent360_src/processors/) | Live sales policy and read-only continuation of verified demo assessments |
| [tools](src/agent360_src/tools/) | Technical pilot planning and the separate lead calculator |
| [channels](src/agent360_src/channels/) | Web, Slack and the private reply rule |
| [steps](src/agent360_src/steps/) | Typed internal draft reused by intake and follow-up |
| [triggers](src/agent360_src/triggers/) | Configured webhook and UTC schedule definitions |
| [notifications](src/agent360_src/notifications/) | Slack notification settings and sender selection |
| [settings](src/agent360_src/settings/) | Call limits, Studio defaults and shared constraints |
| [storage](src/agent360_src/storage/primary.rs) | Primary store, logical role bindings, retention and adapter factory |
| [tables](src/agent360_src/tables/) | Typed lead and qualification schemas |
| [workspaces](src/agent360_src/workspaces/lead_reports.rs) | Report file bounds, expiry and isolated renderer |
| [Draft workspace](src/agent360_src/workspaces/draft_files.rs) | Per-run draft mount and approved word count |
| [offline models](src/agent360_src/fixtures/offline.rs) and [inputs](src/agent360_src/fixtures/inputs.rs) | Test-only responses and public example inputs |
| [demo](src/agent360_src/integrations/demo.rs) | Slack test delivery and demo actions |

The SDK infers trigger types from the five named triggers and the channels. Triggers such as
[daily capacity](src/agent360_src/triggers/daily_capacity.rs) and
[GTM webhook](src/agent360_src/triggers/gtm_webhook.rs) own their settings.
Four `triggered_workflow` pairs identify destinations directly in
[project.rs](src/agent360_src/project.rs). The test notification webhook is
separate. Channel declarations retain the Web and Slack IDs. Selection never
opens a listener or grants delivery rights.

### Optional qualification report

GTM normally registers eight workflows. Studio lists the two typed tables,
workspace and sandbox in **Project Settings → Diagnostic catalog**. An author can propose Rust changes to
a storage policy or table definition. Studio shows affected consumers and
migration impact. Applying a source change never provisions storage or changes
rows. The store policy, definitions and relationships are also available through
`inspect-sources` without database credentials.

To opt into the ninth workflow, set `ENABLE_QUALIFICATION_REPORT` to `true`
in [project.rs](src/agent360_src/project.rs) in a trusted checkout. Regenerate
the index, review both files and rebuild. No setting or inbound chat can
register the workflow. Disable it by reverting that declaration and regenerating
the index. Keep durable data for any required recovery.

Use only synthetic inputs. Run the following commands from the repository root
with no deployment or Slack settings. The host needs a local Docker Engine and
a reviewed Linux image with Python 3 at `/usr/local/bin/python3` and no declared
volumes. Obtain the exact image ID from your trusted local image inventory.
The host runs Docker. The sandbox receives neither a Docker socket nor mounts
from the host. The ordinary Compose harness is deliberately unequipped to run
this optional job.

```sh
cargo run --locked --offline -p agent360-gtm-agents -- generate-sources
cargo run --locked --offline -p agent360-gtm-agents -- check-sources
cargo run --locked --offline -p agent360-gtm-agents -- inspect-sources
: "${GEMINI_API_KEY:?Export GEMINI_API_KEY before starting GTM}"
export AGENT360_EXAMPLE_DB="$(mktemp -d)/report.db"
export AGENT360_EXAMPLE_REPORT_IMAGE="$(docker image inspect --format '{{.Id}}' python:3.13-slim)"
AGENT360_EXAMPLE_REPORT_PROVISION=true cargo run --locked --offline -p agent360-gtm-agents -- start-cli workflows run lead-qualification-report synthetic-1 '{"operation_id":"op-1","lead":{"company":"Synthetic","seats":40,"monthly_budget_usd":1500}}' --json
```

The one-command provisioning grant initializes the v1 schema receipt on a new
binding. Omit it on subsequent launches. Missing storage, missing image,
incompatible schemas and unapproved transitions fail closed. The example
performs no automatic upgrades. SDK release hosts can authorize a compatible
transition with a migration and recovery review as described in the
[storage guide](../../../docs/WORKSPACE_STORAGE.md).

The [workflow](src/agent360_src/workflows/lead_qualification_report.rs) accepts
only direct, authenticated developer requests. It calls the local qualification
tool. The logical `leads` and `lead_qualifications` rows and their operation
receipt share a single atomic record in the selected state store. There are no
new physical SQL tables. A separate scoped record stores the accepted report.
The renderer receives only the decision and estimated monthly amount through a
read-only virtual `input.json`. A bounded pipe returns the single `report.json`.
It has no network, database credentials or repository access. Workflow output
contains an opaque `artifact_id`. Run history still contains the submitted input.

Retry with a fresh run ID and the same authenticated user, operation ID and
input. The existing assessment and accepted report survive restart. Reusing
the operation ID with different inputs fails. A new operation creates a
new assessment and preserves the earlier record. Retrieval requires fresh
authorization and expires after 15 minutes. Expiration denies further access.
Physical retention and backups remain the operator's responsibility.

Run `cargo test --locked -p agent360-gtm-agents lead_qualification_report`
for offline checks. To verify actual process isolation and recovery without
editing the project, set `AGENT360_TEST_RENDER_IMAGE` to the trusted image ID
and run `cargo test --locked -p agent360-gtm-agents durable_report -- --ignored`.
The in-process formatter is used only in the workflow's test fixtures.

### Migration and verification

Every workflow, including the optional qualification report, opens with
`.start(agent360_sdk::builtins::START)` and closes with
`.end(agent360_sdk::builtins::END)`. Lead Intake and Discount Review use
`.conditional_paths(…)?` so either branch can return directly to the same
**END**. These boundaries preserve step IDs, step limits and approval paths.

Each workflow has a dedicated module. The module split preserves the
following external IDs.

| Former module | Active ID and current source |
| --- | --- |
| `gtm.rs` | [gtm-flow](src/agent360_src/workflows/gtm_flow.rs) |
| `hr.rs` | [hr-flow](src/agent360_src/workflows/hr_flow.rs) |
| `pipeline.rs` | [lead-intake](src/agent360_src/workflows/lead_intake.rs), [demo-follow-up](src/agent360_src/workflows/demo_follow_up.rs), [batch-follow-up](src/agent360_src/workflows/batch_follow_up.rs) |
| `showcase.rs` | [capacity-plan](src/agent360_src/workflows/capacity_plan.rs), [lead-audit](src/agent360_src/workflows/lead_audit.rs), [discount-review](src/agent360_src/workflows/discount_review.rs) |

Use these commands from the repository root in a trusted checkout. The first
rewrites [studio.bindings.json](studio.bindings.json) from the typed project.
Run it after structural edits and review the diff. The second command checks
the map and owner files. Both run offline without opening a deployment database.

```sh
cargo run --locked -p agent360-gtm-agents -- generate-sources
cargo run --locked -p agent360-gtm-agents -- check-sources
cargo test --locked -p agent360-gtm-agents
cargo test --locked -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored
```

The Rust writer requires Git. The historical parity test above also requires Node 24. Each selected
[trigger](src/agent360_src/triggers) owns its schedule or webhook policy.
The four explicit `triggered_workflow` pairs in [project.rs](src/agent360_src/project.rs)
are the only editable destinations. The notification test is a separate
opt-in webhook, with its sender policy in the notification declaration.
Only a configured host can activate ingress. Regenerate the source index
after structural edits. Preserve prior release evidence for in-flight work.

For evidence from an isolated Studio checkout, verified backups and
retained releases see [SDK release checks](../../../docs/SDK_RELEASE_CHECKS.md)
and the [upgrade guide](../../../docs/SDK_MIGRATION.md).

Move any legacy `src/agent-defaults.json` and `src/studio.json` changes into
[settings](src/agent360_src/settings/), reconciling both copies first. Build
validation rejects competing defaults. Existing Studio assignments continue
to use the same catalog keys and checked defaults.

The registered primary factory builds the selected SQLite, PostgreSQL or
standalone fixture adapter, or validates a supplied host store. Discovery
does not call the factory. See [workspace storage](../../../docs/WORKSPACE_STORAGE.md)
for scope isolation and migration checks. Keep connection strings, credentials,
business rows and runtime files out of `agent360_src`.

Open **Workflows → lead-intake** in Studio to explore the qualification tool,
the budget review path and the GTM agent step. Open **demo-plan** and follow
the nested workflow to see parallel agenda and discovery steps join before
the internal draft. Neither example has a delivery step or a new trigger.
Run `cargo test -p agent360-gtm-agents lead_pipeline` to exercise both routes
with the offline provider.

Use `.then(...)` for a sequence of compatible typed steps. Choose the effect
explicitly for each step. An agent's `.on_message(...)` derives the route and
surface policy from the same declaration. The webhook remains independent.

Chat graph version 4 validates the input and uses **Call Agent** at
`main/1:generate-response`. The GTM approval gate stays on that step.
SDK **Reply** at `main/2:reply` delivers the approved response once. HR uses
the same Reply without review. The CLI prints the text by default. JSON clients
receive both `content.text` and `content.a2ui`. Direct workflow invocations
and unaddressed webhooks use version `4-generation` and return a string.

## Renamed application state

The example now uses application `gtm-agents-demo`, agent `gtm`, workflow `gtm-flow`,
and test-only fixture releases `gtm-agents-demo-v5` / `gtm-agents-demo-approval-v5`. Gemini
mode uses `gtm-agents-gemini-v5` / `gtm-agents-gemini-approval-v5`. Its Slack settings use the
`AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_` prefix; Compose port/mode settings use
`AGENT360_GTM_AGENTS_*`, and approval uses `AGENT360_EXAMPLE_REQUIRE_GTM_APPROVAL`.
Existing Sales and singular GTM application state, saved runs, identity links and credentials are
not migrated or aliased. Use a fresh example database (or an explicit migration)
and configure the new environment names. Compose retains its existing database volume and project. The rename preserves stored data without migrating old run IDs.

## Start the API

```sh
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-api 127.0.0.1:3600
```

SDK bootstrap configures the API adapter and listens on port **3600**, with local Web
and explicitly mock Slack ingress. Default local bearer token: `agent360-local-demo`.
Set `AGENT360_EXAMPLE_TOKEN` to change it; a non-loopback bind requires an explicit
token. This example maps that verified token to `demo-owner`; production apps must
supply their own authentication and verified identity binding.

```sh
curl http://127.0.0.1:3600/health
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"web-1","thread":"browser-1","content":"What does Agent360 do?"}' \
  http://127.0.0.1:3600/v1/agents/gtm/chat
curl -N -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"stream-1","thread":"browser-1","content":"What does Agent360 do?"}' \
  http://127.0.0.1:3600/v1/agents/gtm/chat/stream
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"event_id":"hook-1","payload":"What does Agent360 do?"}' \
  http://127.0.0.1:3600/v1/webhooks/gtm-webhook
curl -H 'Authorization: Bearer agent360-local-demo' -H 'Content-Type: application/json' \
  -d '{"type":"event_callback","team_id":"demo-team","event_id":"slack-1","event":{"type":"message","user":"demo-user","channel":"demo-channel","ts":"1.0","text":"What does Agent360 do?"}}' \
  http://127.0.0.1:3600/v1/slack/slack/agents/gtm/events
```

The fixture acknowledges queued delivery. Reusing the same event ID and payload
returns the original execution. The fixture uses a local reply sink.

### Generate the Slack app manifest

Fetch `GET /v1/agents/{agent}/slack/manifest` using the API bearer token. To
generate the GTM manifest before creating its Slack app, start a local API
with Slack manifest preview enabled:

```sh
cargo run -p agent360-gtm-agents --locked -- start-api 127.0.0.1:3602 \
  --slack-manifest-mode socket
```

```sh
curl --fail --silent \
  -H "Authorization: Bearer ${AGENT360_EXAMPLE_TOKEN:-agent360-local-demo}" \
  http://127.0.0.1:3602/v1/agents/gtm/slack/manifest
```

For an HTTP Events manifest, pass `--slack-manifest-mode http` and export
`AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_PUBLIC_BASE_URL` as the public HTTPS origin.
The response includes both callback URLs and can be pasted into Slack's app
manifest editor. Socket Mode includes the interactivity callback when a public
origin is configured; it retains socket delivery and omits the HTTP Events URL.
Without an origin, Socket Mode exports no callback URL. Both manifests grant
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
`AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_BOT_TOKEN`. The adapter discovers the workspace from the authenticated bot
token and uses that token to send replies to the original thread.

As the local demo operator, verify the Slack member belongs to that workspace
and is authorized to act as the demo owner. Link that member once using the
same SQLite path the app will use:

```sh
cargo run -p agent360-gtm-agents --locked -- link-slack-user U_EXAMPLE
```

Use the verified member ID in place of `U_EXAMPLE`. This local admin command
grants that member the example's `demo-owner` permissions and persists the link.
At runtime, the adapter reads the sender from an authenticated Slack delivery
and resolves the stored workspace-scoped link. Unlinked senders cannot dispatch
a workflow or approve it. A larger application can manage its own user links
through `bind_surface_user`.

- **HTTP Events** uses `--slack-mode http` and `AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_SIGNING_SECRET`. Configure
  the Slack Events request URL at `/v1/slack/slack/agents/gtm/events` and the
  interactivity URL at `/v1/slack/slack/interactivity` on your reachable HTTPS
  endpoint. Slack's URL challenge verifies the signed Events endpoint.
- **Socket Mode** uses `--slack-mode socket` and an app-level `AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_APP_TOKEN`
  with `connections:write`. Enable Socket Mode, event subscriptions and
  interactivity on the Slack app. The Rust client connects over outbound TLS.

For HTTP Events, you can use ngrok to provide the HTTPS endpoint while the gtm
app listens on loopback. Start the app and tunnel in separate shells from the
repository root. Export the Slack settings in the app's shell first.

```sh
cargo run -p agent360-gtm-agents --locked -- start-api 127.0.0.1:3601 \
  --slack-mode http --require-gtm-approval
```

```sh
ngrok http http://127.0.0.1:3601 --inspect=false \
  --traffic-policy-file apps/examples/gtm-agents/ngrok-slack-policy.yml
```

Append the two callback paths above to the HTTPS URL printed by ngrok. The
[traffic policy](ngrok-slack-policy.yml) forwards only those two HTTPS POST
routes. The Rust app verifies Slack signatures before accepting a callback.

For an approval exercise, add `--require-gtm-approval` and use a fresh SQLite
path for that workflow version. Link the test member in that database before
starting the app. The configured reviewer is the local demo owner. Send the same test message into each mode in turn, confirm the bot
posts approval buttons in the thread, approve with the mapped user, and confirm
there is one final reply. Replay the same delivery and approve again to verify
the workflow and reply do not repeat. For Socket Mode, interrupt the connection
without shutting down the API, then restore it and repeat the message test after
reconnect. Keep this credentialed check separate from workspace tests.

```sh
cargo run -p agent360-gtm-agents --locked -- start-api 127.0.0.1:3601 \
  --slack-mode socket --require-gtm-approval
```

The local tests use protocol fixtures. Verification against a dedicated live
Slack installation is still pending.

Each independently connected agent has its own Slack app and environment prefix.
The example's HR agent stays Web-only. To attach another Slack app, register a
distinct Slack surface and add an agent connection. The API adapter resolves
credentials during agent execution startup. Each connected agent has its own manifest,
callback route and reply credentials.

SSE carries committed execution events with replay cursors plus separate live
`agent_status` frames; it does not stream model tokens.
Direct Cargo runs use in-memory state unless configured for SQLite or PostgreSQL. Workflow/approval details
and payloads belong in authorized storage; default telemetry excludes them.

The GTM agent is displayed as **GTM Bot**. Its registry key and API route remain `gtm`.

## Separate demo data from sales conversations

The offline test fixture and lead-intake workflow retain the example seat arithmetic for SDK tests. They use synthetic company, seat and monthly budget fields. Ordinary GTM chat forwards these details to the configured model as context and withholds both calculator tools. Example assessments and Studio comparison fixtures are unsuitable for quoting Agent360.

## Stop and run deadlines

Runs default to a 120-second wall-clock budget, including queue/approval time.
Set `AGENT360_EXAMPLE_RUN_TIMEOUT_MS` to another millisecond budget, or `0` to
explicitly disable the default. Slack's native Stop cancels matching pending
work and clears thinking. Completed effects remain recorded; synchronous custom
tools may finish their current call. API and CLI cancellation target the root run.
See [run control](../../../docs/RUN_CONTROL.md) for API/SSE usage, authorization,
recovery and precise interruption limits. Update the installed Slack app from
its generated manifest to subscribe to the Stop event.

## Status while the agent works

Live Slack requests use the native thinking/loading indicator for model work,
named tools and response preparation. The final answer is delivered separately
in the request's thread; loading is cleared on success, failure or approval pause.
Install the manifest from the authenticated agent endpoint and reinstall the app
if Slack requests the new `assistant:write` permission. No private model thoughts,
tool arguments/results or raw errors appear in status. The manifest enables Agent
view, disables the unimplemented Tasks tab and retains Socket Mode when selected.

CLI agent/workflow/message commands print activity on stderr while preserving
final stdout. Web chat SSE provides `agent_status` with `active` state; no web-chat
frontend currently exists here. See [provider documentation](../../../docs/PROVIDERS.md#visible-activity-during-chat)
for native status compatibility, rate limits and replay limits.

## Slack starts but does not answer

Match the Slack app's **Enable Socket Mode** setting to
`AGENT360_GTM_AGENTS_SLACK_MODE` in the private root `.env`. A verified HTTP
callback does not receive messages while Slack routes them through Socket Mode.
Use `socket` with an app-level token when Socket Mode is enabled, or `http` with
the verified public callback when it is disabled. Clear
`AGENT360_EXAMPLE_SLACK_MANIFEST_MODE` after manifest preview; a stale preview mode
can conflict with the selected live transport. Recreate only the API after changes:

```sh
docker compose --profile gtm-agents up -d --no-deps --force-recreate example-gtm-agents-harness
```

Also link the verified Slack sender against the Compose database, rather than a
separate Cargo/SQLite store:

```sh
docker compose --profile gtm-agents exec example-gtm-agents-harness gtm-agents link-slack-user gtm U_EXAMPLE
```

Use your verified member ID. The link authorizes that member as this local demo's
owner; do not link arbitrary senders. Replies appear **in the thread under the
original DM**. Check for a reply/thread badge rather than only new top-level
messages. A healthy API or successful direct Gemini call alone does not prove
Slack event receipt, sender authorization or reply delivery.

## Sales conversations in a thread

Use a fresh thread for each buyer. The short-term window holds eight entries including tool exchanges. In a follow-up, ask the agent to restate the proposed test, address an objection or draft a next step. To change assumptions, correct them in the same thread. Inspect [run diagnostics](../../../docs/OBSERVABILITY.md) for model and tool activity.

## Compose

Run from the repository root. In the private root `.env` set
`AGENT360_GTM_AGENTS_SLACK_MODE=http`, `NGROK_AUTHTOKEN` and the three
`AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_` settings ending in `BOT_TOKEN`,
`SIGNING_SECRET` and `PUBLIC_BASE_URL`. Use an HTTPS origin without a path.
Both profiles run the same Slack tunnel check and ngrok alongside the GTM services.
Choose either the command below or `docker compose --profile full up --build -d --wait`.
See [GTM Compose profiles](../../../README.md#gtm-compose-profiles) for Studio registry access and the full stack.

```sh
test -f .env || cp .env.example .env
# Set GEMINI_API_KEY in the private .env file before startup.
docker compose --profile gtm-agents up --build -d --wait
curl --fail http://127.0.0.1:8000/health
```

This starts `example-gtm-agents-postgres`, `example-gtm-agents-harness`
and `example-gtm-agents-studio-web` at http://127.0.0.1:3000.
[Sign in to GTM Agents](../../../docs/STUDIO.md#gtm-compose-sign-in) with the configured or generated Studio credential. The API
waits for PostgreSQL, stores runs and Slack links in a named volume, and
publishes its HTTP port on loopback. PostgreSQL defaults to 127.0.0.1:15432.
The API selects Gemini/Flash-Lite by default and fails preflight without
`GEMINI_API_KEY`. Use Cargo tests for simulated responses. Slack and ngrok credentials are still required. The default local development API token is `agent360-local-demo-only`.
If port 8000 is already occupied by an older stack, set
`AGENT360_GTM_AGENTS_API_PORT=8002` in your root `.env` or on the startup command.

The current root project is `agent360-rust`. The earlier Sales Agent backend,
Nginx frontend, and their database belong to another Compose setup whose
definition is absent from this checkout. The Rust project uses its own
database volume. Existing data remains available in the earlier stack and is
outside this example's automatic migration.

| Optional service or mode | Run it |
| --- | --- |
| Offline one-shot demo | `docker compose run --build --rm example-gtm-agents` |

For manifest preview alone, set Slack mode to `off`, choose the manifest mode
and target only `example-gtm-agents-harness`. Clear the preview setting before
normal startup. Fetch the manifest at `/v1/agents/gtm/slack/manifest` with the API bearer token.

Disable Socket Mode in Slack. Enable Event Subscriptions and Interactivity,
and set their request URLs to the configured public origin followed by
`/v1/slack/slack/agents/gtm/events` and `/v1/slack/slack/interactivity`,
respectively. Confirm Slack verifies the Events URL. The ngrok policy permits
only HTTPS POST requests to these paths and disables request inspection.
Avoid running a second tunnel for the same hostname.

Link a verified member through the same database before using Slack. Run
`docker compose run --rm example-gtm-agents-harness link-slack-user U_EXAMPLE` with the
verified member ID. Set `AGENT360_EXAMPLE_REQUIRE_GTM_APPROVAL=true` for the
approval workflow variant. Use a fresh development database for a different
workflow release.

Compose passes only the declared GTM integration settings, and gives the
ngrok token only to the ngrok service. Local Docker administrators can inspect
container environment values. Keep credentials in the untracked root `.env`.
SQLite remains available for direct Cargo runs.

Use `docker compose --profile gtm-agents stop` to stop the GTM services and retain their
containers and volume. This also stops ngrok.

## Environment template

For direct Cargo runs, copy the [app template](.env.example) to `.env` in this
application folder, uncomment the settings for your selected mode, and export
it in your shell. The agent execution reads the process environment. Compose reads
the separate root `.env` automatically.

Discover the settings for a specific mode or update the template from the
application's declarations without loading credentials or starting a service.

```sh
cargo run -p agent360-gtm-agents --locked -- discover-env --storage sqlite --slack-mode http
cargo run -p agent360-gtm-agents --locked -- discover-env --slack-manifest-mode socket
cargo run -p agent360-gtm-agents --locked -- env-example --check apps/examples/gtm-agents/.env.example
cargo run -p agent360-gtm-agents --locked -- env-example --write apps/examples/gtm-agents/.env.example
```

For the copy step, set any needed values in the copied file before exporting it.

```sh
test -f apps/examples/gtm-agents/.env || cp apps/examples/gtm-agents/.env.example apps/examples/gtm-agents/.env
set -a
. apps/examples/gtm-agents/.env
set +a
```

`.env` is ignored by Git; the template contains no real credentials. Shell loading
executes the file, so use a file you trust.

### Connect VS Code to the Compose database

Compose publishes PostgreSQL only on `127.0.0.1:15432` (override with
`AGENT360_COMPOSE_POSTGRES_PORT`). For a PostgreSQL connection in VS Code use host
`127.0.0.1`, port `15432`, database `agent360`, user `agent360`, and the configured
`AGENT360_COMPOSE_POSTGRES_PASSWORD` from the private root `.env`. Disable SSL for
this local development connection. The hostname `example-gtm-agents-postgres` works inside Compose,
not from VS Code running on the Mac. A dedicated database-client bridge enables
loopback publication while the application database network stays internal. Changing the port requires recreating the
PostgreSQL container while retaining its named volume and reconnecting the API.

Schema version 2 exposes `users.user_id`,
`triggered_workflows.triggered_workflow_id`, and
`workflow_runs.workflow_run_id` / `parent_run_id`; see
[the storage guide](../../../docs/FANOUT.md#database-tables-and-ids).

### Notification webhook and follow-up conversations

The authenticated `/v1/webhooks/notification-test` route binds directly to SDK Notify Group.
The SDK validates the keyed batch and runs private delivery children through
the configured Slack installation. Neither execution plan is a project workflow.
Recipients must be verified canonical users. Each selected user receives a new
private DM thread. Users can reply in their thread with
notification context retained. The demo owner is explicitly authorized to send.
See [NOTIFICATIONS.md](../../../docs/NOTIFICATIONS.md) for payloads, authorization,
receipts, retry and cron fixture coverage. No recurring notification schedule is enabled.

### Offline Studio showcase

Run `cargo test --locked -p agent360-gtm-agents showcase_runs_locally` from
the repository root. The fixture runs without Slack or a model provider.

* The 09:00 UTC tick dispatches `daily-capacity` once. The `capacity-plan`
  graph estimates five days in order and returns 18 slots. The test reads
  the recorded events and trace context as the scheduler and verifies
  that another caller cannot inspect the run.
* In Studio, open **Workflows → Lead Audit → Test**. The sample retains one
  invalid row at index 1. An empty batch fails before iteration.
* **Discount Review** routes 10 percent through policy. At 15 percent the
  fixture waits for approval, records the decision and resumes.

Use **Triggered Workflows → Daily Capacity → Graph** to see the cron entry.
The definition under **Workflows** starts at the planning step. Isolated
tests do not populate **Runs & traces**. That view shows recorded runs
available to the connected caller.

See [Workspace selection and storage](../../../docs/WORKSPACE_STORAGE.md) for the registered primary factory, multi-project grants, durable bindings and verification steps.

### Follow one definition across the project

Open `src/agent360_src/project.rs`. The SDK selections come first. Both message
workflows resolve Reply through `p.reply()?`. Removing that selection prevents
assembly. The Slack Message event is wired only to GTM. HR remains web-only.
Common budgets come from project settings with the host ceiling applied.
The HR model uses the normal loop. GTM retains its verified follow-up handler.

GTM attaches `plan_agent360_pilot`, `qualify_lead` and the sales processor. HR has neither tool. The processor keeps the example calculator out of model-driven sales turns.
Lead intake calls `qualify_lead` directly in the `qualify-lead` step. Sales review receives the
result with the qualification tool disabled. Try twelve seats at a monthly USD budget
of 300 and 299 in the offline fixture. The first produces a demo plan and the second
a budget review. Inspect the intake step's single assessment attempt.
Only v5 runs can resume in this example. Before upgrading an existing installation, check for unfinished earlier runs and deliveries. Keep the matching worker available to drain them. Preserve the database, credentials and workspace identity bindings.
Regenerate the Studio index after changing source and use check-sources before review.

### Build and workspace verification

Cargo runs the SDK build hook for the monorepo. Use `cargo run --locked -p agent360-gtm-agents -- generate-sources`
from the trusted project after changing registrations, then run `check-sources`
and `inspect-sources` in place of `generate-sources`. In an authorized workspace
use `projects list`, `projects show --project gtm` and prefix execution or source
commands with `--project gtm` (use the granted project ID).
Selection verifies both the entry point and reviewed index. Only the matching
build root can generate or check files. Inspection uses embedded evidence and
does not open a deployment database.

For the container image, rebuild with
`docker compose --profile gtm-agents build example-gtm-agents-harness`.
Inspect the compiled metadata with
`docker compose --profile gtm-agents run --rm --no-deps example-gtm-agents-harness inspect-sources`
before restarting. Inspection requires no provider or Slack call.

### Project identity

The `identity(Identity { … })` entry in `project!` registers caller verification
and a separate outbound credential provider. Local, bearer and Slack sign-in
continue to use the caller policy. Only explicit host calls to
`project.agent_token("gtm", None)` or `project.agent_token("hr", None)` read
`AGENT360_EXAMPLE_GTM_AGENT_TOKEN` or `AGENT360_EXAMPLE_HR_AGENT_TOKEN`.
These optional credentials are independent of Gemini. The example uses static
tokens and rejects user delegation. Keep them out of messages and logs.

### Draft workspace

Send `/word-count Schedule a demo` to GTM or HR as a signed-in user. The
response is `Word count: 3`. The prefix selects this command explicitly.
Other messages follow the existing agent and review paths.

[project.rs](src/agent360_src/project.rs) registers the top-level identity policy and
the draft workspace. This workspace owns its per-run memory mount at `/drafts`,
local sandbox and runtime. GTM and HR request the mount and word-count command
through their workspace permissions. Each agent stages a nonblank draft up to
16 KiB as `/drafts/draft.txt`. The SDK copies it to private scratch space, runs the
pinned `/usr/bin/wc -w draft.txt` with fixed arguments, and cleans up scratch
space. Draft text never becomes a command argument. The SDK keeps execution
receipts in `$HOME/.agent360-gtm-drafts`. Use this command on trusted,
single-operator Unix hosts with a writable home directory. Ordinary chat and
source inspection do not need the executable or create this directory.

### Report workspace

The opt-in qualification report uses the named `lead-reports` workspace with private per-run memory. `render-report` alone requests the isolated `report-builder` Sandbox. It stages input.json (512 bytes maximum), captures report.json (1024 bytes maximum), permits no network and keeps the one-second rendering deadline and 15-minute file lifetime. Normal GTM and HR chat requests receive neither capability. The renderer requires the approved locally pinned Linux Python image. There is no host fallback.

Use the reviewed release's original graph for recovery. Check the durable qualification and artifact receipts before retrying and retain prior contracts when rolling new work back. A reviewed mount or provider change requires a rebuilt release. Existing artifacts remain subject to their original owner and expiry checks.

## Generated Studio stack

From the Agent360 repository root use `agent360 studio setup` followed by `agent360 studio start`. The CLI discovers this example automatically. See the [CLI setup guide](../../../docs/DEVELOPMENT.md#launch-studio-with-the-rust-cli) for inputs, alternate paths and ports, multiple applications and optional Slack transport.
