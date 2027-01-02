# Agent360 Studio

Studio is a separate React application in [apps/studio-web](../apps/studio-web).
It connects to one configured application server. Runs and PostgreSQL connections
belong to that server. Closing the browser does not stop a run.

## Project sources

Open **Project Settings → Project source** at `/connect-project` to inspect a local or hosted Git revision without signing into a harness. This requires an explicitly configured [source connector](SOURCE_PROVIDERS.md). It runs independently of the existing development writer.

Choose **Open local repository** and approve the request on your workstation, or **Connect with GitHub** and authorize the [GitHub App](SOURCE_PROVIDERS.md#github-app-setup). Neither requires entering a source access token. For GitHub, use [a GitHub folder link](SOURCE_PROVIDERS.md#connect-with-a-github-folder-link) to locate a project directly. Confirm the commit before opening.

The workspace header shows the repository, branch (or **Detached HEAD**) and short source commit across Dashboard, Runs & traces and other workspace views. Open **Source details** with a click or Enter for the project directory, full hash and copy button. A separately identified deployed commit may differ from the inspected source. A linked local checkout takes precedence and needs no remote. Otherwise the connected source must match the active tenant, project and application. **Connect project** appears when matching source details are unavailable. Reload to reread local checkout status. If the pinned branch moved, reselect the project in **Connect project**.

### Submit a Git review

With an authorized hosted project selected, look for **Review access**. Choose a mapped file, edit the draft and use **Preview changes**. Check the repository, target, base commit, owners, affected placements, migration or policy warnings and every file diff. A local comparison cannot submit. Without a verified build, a configured review client and the required grants, discovery stays read-only.

**Confirm and open review** writes the confirmed patch to a dedicated branch and requests review at the provider. To revise an open review against the same base, select its number under **Destination** and preview the complete replacement diff. Changes must have the same affected owners. Studio keeps the draft in the current tab on a conflict or denied operation. Copy it before refreshing, changing projects or leaving the page. A new review, merge or refresh cannot activate a release.

If the response is lost, retry the same confirmation. **Review history** shows the last 20 submitted intents for this project and principal. **Check provider** reconciles a recorded head. A pending intent with no recorded head needs the same preview and submission to reconcile. A head changed outside Studio needs a fresh review. The proposed revision is the review branch commit. Merged is the provider's confirmed merge commit. Deployed comes from the independent runtime record and can remain older or unavailable.

After review and merge in the Git service, switch a clean local checkout to the destination branch and run `git pull --ff-only`. No database export is involved. After a developer merges an independent change, use **Refresh** to resolve the new Git revision. Supply fresh verification evidence for that revision before submitting further changes. Rebuild and deploy through the ordinary release process.

## Reuse an agent, tool or workflow

Open **Agents → Tools → Qualify Lead → Where used**. Follow the GTM tool or the
Lead Intake step. The same workflow can have different mappings and review
rules in each place. From the caller choose a tool or step, search by purpose,
then choose a new or existing placement. Preview the input mapping, alias and
result. Confirm which caller would change before opening the source.
The preview is temporary. It does not generate Rust or change deployment.
Apply the intended edits in the caller's source through the usual Git review.
To change the definition itself, first review all its consumers. Recheck
mappings after a revision change. Playground uses the configured agent profile.

Open **Triggered Workflows → Definitions**, select a workflow and choose **Access** for execution policy and **MCP Servers** for
server operations. **Project Settings → Connected Apps** separates app setup
from grant readiness. Verify the affected operation and resource before
reviewing account changes. A User binding can only use approved operation
exceptions. Personal requests stay private at the originating channel.
A System binding can use its root, parent or an eligible alternate system
account. The preview shows affected paths. Apply reviewed policy in project
source. See [provisioning and recovery](COMPOSITION_ACCESS.md) and the
[walkthrough](STUDIO_COMPOSITION_ACCEPTANCE.md).

## Navigation and diagnostics

Dashboard lives at `/`. Browse `/agents`, `/workflows`, `/steps`, `/tools`,
`/triggers` or `/triggered-workflows`. Component links use `component`, `tab`,
`step` and `q` search parameters. Open `/runs` or bookmark `/runs/<runId>`
with optional `?view=operations` or `?view=events`. Old root bookmarks with
a category, component or `#runs` migrate after sign-in. An unknown URL returns
a 404 page with a link to Dashboard.

TanStack Start uses the shared `src/routes/_studio.tsx` session layout.
Feature UI and styles live under `src/components`. The typed client is in `src/api`.
The Rust gateway, session store and connector live in `apps/studio-api`.
Vite regenerates the router tree.

See [observability](OBSERVABILITY.md) for Dashboard metrics and run diagnostics.

## Axum transport and local development

The `agent360-cli` package builds one executable, `agent360`. From the repository root run the following to serve the UI and its API together. The registry configuration for the shared UI must already be available to Bun.

```sh
cargo build --locked -p agent360-cli
(cd apps/studio-web && bun install --frozen-lockfile && bun run build)
target/debug/agent360 studio serve
```

Open http://127.0.0.1:3612. For hot reload, run the API with `PORT=3613 STUDIO_ORIGIN=http://127.0.0.1:3612 target/debug/agent360 studio serve` and run `bun run dev` from `apps/studio-web` in a second terminal. Vite forwards the API and callback paths with the original host. Keep the static build available when starting Axum.

| Setting | Purpose |
| --- | --- |
| `HOST`, `PORT`, `STUDIO_ORIGIN` | Listening interface, port and exact browser origin. Defaults use numeric loopback on 3612. Use HTTPS for a remote origin. |
| `STUDIO_ASSETS` | Static client directory. Defaults to `apps/studio-web/dist/client`. Ship the paired client and executable together. |
| `AGENT360_SERVER` | Trusted development harness origin. Defaults to http://127.0.0.1:3600. |
| `AGENT360_STUDIO_SOCKET` | Private harness socket, selected in place of TCP for Compose. `AGENT360_PUBLIC_API` supplies the display origin. |
| `AGENT360_STUDIO_TARGETS` | CLI-generated per-project mapping of private sockets, binding metadata and public origins. Selection uses only the authorized keys. |
| `AGENT360_STUDIO_READER`, `AGENT360_STUDIO_WRITER` | Optional private sockets. The reader uses SDK repository discovery. The writer requires a matching local project, approved operator, host role and branch. |
| `AGENT360_SOURCE_APPROVAL_DIR` | Absolute, private directory owned by the Studio user for one-use local approvals. |

The browser sends JSON to `POST /api/studio/v1/{operation}` with its same-origin cookie. Only `connect` accepts the Studio token. The Rust service checks Host and Origin, stores the upstream token in memory and invalidates sessions after an hour, on disconnect, on switch or on revocation. Source sessions expire within 15 minutes. The only provider callback is `GET /auth/github/callback`. `GET /ready` checks the private transport. Runtime permissions and any confirmation for a live operation still come from the harness. HTTP errors include a request ID and omit upstream bodies. The test watcher streams SSE and aborting it closes the subscription. Run history uses a sequence cursor.

Use the [CLI guide](DEVELOPMENT.md#launch-studio-with-the-rust-cli) to generate a separate Compose stack. The checked-in profiles keep their original service names and volumes. Keep the Studio, reader and writer images on the same release. For rollback, stop those services, restore their matching prior images and Compose definitions, and sign in again. Preserve all volumes. Reconcile any outstanding journal before changing writer versions. Run only one writer against a checkout.

## GTM Compose sign-in

Start either [GTM Compose profile](../README.md#gtm-compose-profiles).
Open **http://127.0.0.1:3000**, choose **GTM Agents**, paste your Studio token
and select **Connect**. Use the numeric loopback address for the origin check.
Disconnect to end the session. Reuse the same token after disconnecting,
after a one-hour session expires or after Studio restarts.

### Choose a credential

* Set `AGENT360_EXAMPLE_STUDIO_TOKEN` in your shell or the ignored root
  `.env`. The exported value wins, including an empty override. Use 24–1024
  visible ASCII characters without spaces and a value different from
  `AGENT360_EXAMPLE_TOKEN`. For example, generate a random value privately
  with `openssl rand -hex 32`. Startup reports custom-token mode without
  printing the value. Use the value from your configured source.
* If unset or empty, the harness generates 32 random bytes once and stores
  the hex token in a private file on the project-scoped `gtm-studio-state`
  volume. To display it explicitly in a private terminal at the repository root,
  run

```sh
docker compose --profile gtm-agents exec -T example-gtm-agents-harness cat /studio-state/token
```

The retrieval command is for generated mode only. The generated value survives
container recreation. A custom override leaves that value intact, so clearing
the override reactivates it. Recreate the harness and Studio after changing
configuration to revoke old sessions. Keep the same network override files
used at startup. Avoid sharing terminal output, resolved Compose configuration
or container inspection data. Docker administrators can access container secrets.

### Access boundary

Studio's server forwards requests over a private Unix socket with owner-only
permissions. Only the harness and gateway mount the socket volume. Only the
harness mounts token storage. The ordinary API on http://127.0.0.1:8000 and
the Slack tunnel cannot grant Studio access. The browser receives an HTTP-only
session cookie. Source writing requires a host grant in linked mode.

## Direct loopback API credentials

Use a loopback listener for the example. Generate a private token with
`openssl rand -hex 32` and set `AGENT360_EXAMPLE_STUDIO_TOKEN` in the ignored
repository-root `.env`. Copy just the value into Studio's Connect form.
The direct GTM loopback API checks the process environment first, then the
root file when launched inside this workspace. An exported value takes
precedence. Unset it to return to the file value. Only the Studio token
is imported. Other variables such as model, Slack and database credentials
still require explicit configuration.
Use at least 24 characters with no whitespace and a different
value from `AGENT360_EXAMPLE_TOKEN`. Restart the API after changing it.
Keep credentials out of version control and browser URLs.

```sh
: "${GEMINI_API_KEY:?Export GEMINI_API_KEY before starting GTM}"
export AGENT360_TRACE_CAPACITY=12000
cargo run --locked -p agent360-gtm-agents --bin gtm-agents -- start-api 127.0.0.1:3600
```

Memory and SQLite support read-only discovery. For publication, set the
AGENT360_EXAMPLE_POSTGRES_HOST, POSTGRES_DB, POSTGRES_USER and POSTGRES_PASSWORD
settings, each with the AGENT360_EXAMPLE_ prefix, before startup. Use a disposable
local database for testing. Back up existing data before upgrading. The storage
adapter creates the [catalog tables](../packages/storage/migrations/catalog.sql)
on open, so the database role needs schema creation privileges. The application
reconciles code definitions before accepting traffic. Changed code defaults can
create candidates while preserving published values. Resolve incompatible
definitions before retrying startup.

The following session behavior requires a Studio-enabled API.

Open http://127.0.0.1:3612. Studio checks for an existing session before
showing the connection form. If prompted, paste the Studio token. Disconnecting
returns you to the form. AGENT360_SERVER defaults
to http://127.0.0.1:3600. Set STUDIO_ORIGIN to the exact browser origin if
changing ports. The gateway keeps credentials in process memory with an
HTTP-only session cookie. Restarting Studio requires reconnecting. Use HTTPS
for remote servers. Deploy the [paired Axum image](#axum-transport-and-local-development) for production.

## Review a change

The example grants full access to its local Studio token. Custom hosts implement
IdentityVerifier::studio_access to grant catalog access, optionally restrict
component keys, and authorize editing, preview, publication, execution and
tracing independently. Chat authorization alone grants no Studio access.

The dashboard uses the authorized catalog for component counts and shortcuts.
Open a workflow or tool to inspect its configuration. The agent Playground requires execute, preview and full catalog access. With trace access you can open a recent
run directly in the waterfall. Status totals cover up to 200 visible executions.
Recent runs shows the five newest timestamped executions. Older checkpoints
without a creation time remain available in Runs & traces.

The top bar shows the current location. Select a parent to return to the filtered
collection or the agent settings. Browser history and reload preserve the
component or trace tab. Choose a category in the sidebar to search its collection. Switch between
list and grid using the controls next to search. The browser remembers each
category's view for your account and workspace. Select a component for its
own detail page. Back restores the collection and search. The category,
component and search text appear in the URL, so keep secrets out of search.

Agent and workflow pages open on **Settings**. On an agent, use the shortcuts
to review **Instructions**, assigned **Tools** and **Surfaces**. General
settings include the model, call limit and exposure when the project allows
editing. **Runs** and **Tests** follow configuration on agents, workflow
definitions and triggered workflows. Old singular Test links for these
components open Tests. Steps, tools and models retain their one-off tests.

## Inspect runs and automate checks

**Runs** shows the newest authorized executions first, 15 at a time. Filter
by status, time range or exact run ID. Select a row to inspect it, then use
**Back to runs** to keep your filters or **Open trace** for the full trace.
Agent history includes addressed runs and recorded invocations by key.
Workflow definitions include all authorized calls to that workflow. A
triggered workflow includes only root runs from its binding and destination.

**Steps** lists the SDK's read-only **START** and **END** steps. Studio
includes both in generated workflows. On the graph, the trigger leads to
**START**, followed by the executable steps. Each outer exit leads to the
same **END**. Select either boundary to inspect its connections.

In **Runs** and **Tests**, **START** shows when execution began, excluding
queue time. Resuming a paused run preserves that time. **END** stays pending
until the run succeeds, fails or is cancelled. Only a successful return
highlights a path into **END**. Older runs may lack these timestamps.

For workflows, solid lines show recorded choices and dashed lines show
alternatives. Select a step for its visits, decisions, approvals, attempts
and timing. For agents, expand the run to see each model iteration, retry
count, tool outcomes and finish status. Older runs may lack a saved plan
or loop history. Studio does not guess the path from today's configuration.

1. In **Evals**, create a named check for text, JSON, a workflow step ID,
   a successful tool call or an iteration limit.
2. Open **Tests** on the component. Use the registered example or save a
   case with a synthetic input and a reusable eval. Definitions are local
   to this browser, viewer and project. Avoid secrets and real user data.
3. Choose **Run** or **Run all**. Studio checks outputs automatically and
   keeps results in memory. **Inspect** shows the execution with each result.
   A failed assertion is distinct from an execution error.

The harness must approve the target and grant execution. Workflow tests
exercise pure workflows directly and bypass triggers. Published default-loop
agent tests require confirmation and can use real providers and tools.
Stopping a suite lets the current case finish. Use Playground for isolated
conversation testing.

Open **Agents → Playground** to test a conversation. The same Playground
opens from agent details and older Live chat bookmarks. It uses private
test state and simulated tools. Real user messages arrive through the
surfaces configured for the agent.

**Appearance** offers a dark mode switch and shared palettes including Accord360.
The browser remembers both choices. Choose **Use system setting** to follow OS changes.

## Set up and test Slack from an agent

Open **Agents → GTM → Surfaces → Configure Slack**. The GTM demo declares a Slack installation for `gtm`. A new Rust agent with a Slack binding still needs its own host-declared Slack connection, unique surface and Slack app before it can receive live messages.

### First setup

1. Use the [linked local Compose setup](#git-backed-studio-in-local-compose). Rebuild the harness and Studio web together. Keep your Compose project, repository, branch and network override. If you have no Slack credentials yet, start these services with `AGENT360_GTM_AGENTS_SLACK_MODE=off`. Leave the manifest preview environment variable empty. Existing live installations can keep their current transport.
2. In **Configure Slack**, choose **HTTP Events** and supply the public HTTPS origin with no path, or choose **Socket Mode**. Socket Mode can receive events without a public origin. Use **Preview manifest → Copy manifest**. Create an app from the manifest at [Slack apps](https://api.slack.com/apps) or review the change in an existing app's **App Manifest**. Install or reinstall it in your workspace. Studio does not change the Slack app or require an app configuration token.
3. Enter the installed bot token (`xoxb-`) and the HTTP signing secret from **Basic Information**, or the Socket Mode app-level token (`xapp-`) with `connections:write`. Select **Verify bot**. Review the workspace and bot user IDs before selecting **Save credentials**. [Slack auth.test](https://docs.slack.dev/reference/methods/auth.test/) verifies the bot token. The second field gets a format check. A live DM tests the full path.
4. If the transport already matches, restart only the harness. If you started with Slack off or changed mode, set `AGENT360_GTM_AGENTS_SLACK_MODE` to `http` or `socket` in the Compose environment and recreate the harness. Use the same Compose files. In HTTP mode, route the origin to the harness and verify the Events URL in Slack. The bundled tunnel still reads its public URL from the Compose environment. Keep it aligned with the manifest.
5. Reopen the panel. **Test connection** checks the running bot. It does not use a staged replacement, send messages, or run a model.

### Test the agent through a real DM

Choose **Test agent in Slack → Copy test message → Open DM**. Send the exact message once from a linked Slack member within five minutes. The DM runs the published workflow with its normal model, tools, approvals and costs. Starting a check in Studio sends nothing. The [Slack DM link](https://docs.slack.dev/interactivity/deep-linking/) uses the desktop client. You can also open the bot's Messages tab manually.

Studio matches the full prompt line as plain text or Slack code, then tracks the verified event through member lookup, workflow admission and reply delivery. Read the reply in its Slack thread. Use a fresh check if the previous one expired or the harness restarted.

- **Waiting for a matching, verified DM** means no matching message has passed transport and installation verification. For HTTP, compare the active callback shown in Studio with Slack's Events request URL and verify the tunnel. If using the bundled tunnel, check it with `studio_compose ps ngrok` using the [linked Compose setup](#git-backed-studio-in-local-compose). Starting only the harness and Studio leaves a stopped tunnel down. For Socket Mode, check the connection and which client receives the event.
- **Member isn’t linked** means the verified DM reached this installation. Check the sender's member link against the same application database. Changing a bot token cannot grant a sender access.
- **Workflow or queue failure** means the harness received the event. Inspect the failure before retrying. A request rejected during identity lookup can appear in VictoriaTraces without creating a run. See [telemetry skills](OBSERVABILITY.md#project-telemetry-skills).

If the run pauses or fails, inspect **Runs & traces**. If delivery is uncertain, inspect the thread before retrying. Closing the panel ends polling and leaves the real run alone. The short-lived check stores no conversation transcript. Normal application retention still applies to the DM and run.

The [GTM example's member link](../apps/examples/gtm-agents/README.md#slack-starts-but-does-not-answer) grants demo-owner access. A trusted operator must verify the member ID and link it on the same harness and database. Studio never grants this permission as part of a test.

### Credential storage and rotation

Linked mode enables private storage on the harness. Only full operators with edit, preview, publish and execute rights can save. The gateway forwards credentials over the private Studio connection. They stay out of generated Rust, Git, catalog drafts, browser storage and API responses.

- The harness writes an encrypted bundle per application, agent and surface to `gtm-studio-state` at `/studio-state/slack-<id>.enc`. The bundle includes the transport, origin, installation IDs, bot token and signing secret or app-level token.
- The harness generates a separate AES-256-GCM key in `gtm-studio-keys` at `/studio-keys/slack-<id>.key`. Directories use mode `0700` and files use `0600`. Only the harness mounts both volumes. Anyone with access to both volumes can decrypt the credentials. Protect and back up both separately. A missing key or corrupt bundle blocks activation.
- The next matching live startup uses the saved credentials ahead of environment values. Existing environment values are left in place. Off, fixture and preview modes never activate the saved bot. **Replace credentials** rotates credentials for the same workspace and bot. A failed startup with invalid credentials can be recovered by recreating with Slack off and replacing the credentials in Studio. Keep the volumes when rebuilding.
- Other hosts can continue managing secrets through their existing runtime settings. The Web panel shows its chat endpoints and checks the published route with the host's existing identity policy.

## Explore workflows

Select **Triggered Workflows** in the sidebar to open the registered bindings at `/triggered-workflows`. Each row shows a
trigger, its destination workflow and the addressed agent for a user message.
Open a row for binding Settings, then Graph to see exactly that trigger and the destination workflow. Use Open workflow for the definition. In the demo, the GTM user
message and GTM webhook both open GTM Flow. The HR message opens HR Flow,
and Notification Test opens Notification Batch. This view shows registration,
not current surface availability. Local trigger drafts are excluded. Use
**Definitions** to see all definitions at `/workflows`, including nested workflows. Choose **Runtime schedules** in either heading to view schedules, their history and permitted controls.

Open **Definitions**, select a workflow and choose **Graph** for Start through End without triggers. React Flow provides pan, zoom and fit
controls. Follow the main sequence downward. A loop body sits beside its decision
with separate **Repeat** and **Recheck** arrows. **Done** continues to the
next step. For example, Daily Capacity checks Days Remaining after each
Estimate Day and exits to Total Capacity. The graph shows a limit when the
server supplies one. Branches use the paths and label positions computed by ELK.
Select
a node or use **Inspect step** to see destinations. **Focus step** centers the selected card at a readable zoom. Open the linked agent,
tool or workflow. **Step details** shows the registered configuration.
Open **Triggered Workflows → Steps** to search definitions by name or workflow.
**Where used** links each authorized registration to its graph. Declare the same
stable ID with `TypedStep::definition` or `StepDefinition::new` for implementations
that belong together. Each definition version appears once. Unnamed registrations
stay separate even when local node names match. Tests use the selected registration. Add executable steps in application code.
Studio has no executable step creation API.

## Add a surface

Select **Agents**, open the agent and choose **Surfaces**. On a writable
catalog, each eligible connection offers **Add**, **Enable** or **Disable**.
Review the change and publish it. Each change affects only this agent.
GTM starts with Web and Slack attached. HR starts with Web only and has
no catalog permission to attach Slack.

In a linked SDK project, select the proposed surfaces under **Rust configuration**
to preview the agent's `.channels(...)` call. This preview is local to the
page. Edit the existing agent through an authorized source review, preserve
its message handler and rebuild. The creator role can generate new agents
but cannot overwrite an existing Rust definition.

Selecting Slack requires a registered surface and a separately installed
app with an agent-specific server connection. Each live connection needs its
own registered Slack surface ID. The GTM bot's connection stays with GTM.
Keep credentials on the server.
A [Slack configuration token](https://docs.slack.dev/authentication/tokens/)
manages app manifests. Delivery uses a bot token. Incoming HTTP requests
use the signing secret and Socket Mode uses an app-level token.

In a custom application, explicitly authorize a currently unattached transport
when composing a message agent. For example, with an installed Slack adapter
and an existing Web registration, use

```rust
let sales = MessageAgent::new(registration)
    .surface(("web".into(), ChatSurface::Web))
    .allow_surface(("sales-slack".into(), ChatSurface::Slack));
sales.on_message(&mut config, workflow)?;
```

The host still owns connections and credentials. An eligible transport alone
accepts no messages for this agent. On a PostgreSQL-backed server the Studio
flow requires edit, preview and publish access. A component allowlist must
include the agent, destination surface and prospective binding key, such as
`binding/["sales","sales-slack"]`. Choose **Add** on the available surface,
review and publish. Cancel leaves routing unchanged. A conflicting generation
requires a reload. Each accepted addition is versioned as a surface option
that produces a binding in the published snapshot. The attachment survives
restart. The UI does not provision transports, remove attachments or copy
history to other channels.

## Configure prompts

Open **Agents**, select the owning agent and choose **Instructions**. Use **Markdown** to edit and **Preview** to check formatting. Raw HTML, external images and clickable links are disabled. Choose **Save & review** and check
the diff against the active generation. Publish to the displayed environment
to affect new runs. Reload and reconcile if the generation changed. Use **Versions** to inspect published agent states, including the display
name, instructions, limits, model, memory, tool connections and surface bindings.
Generation numbers may skip changes made to other agents. Drafts and inactive
developer candidates are excluded. Only retained PostgreSQL snapshots are shown.

Choose **Restore version**, review the differences and publish the restore.
This requires edit, preview, publish and access to all owned settings. The
server checks the active generation and current registration constraints before
committing one new generation. A changed registration or incompatible code-only
setting can prevent restoration. The agent ID stays fixed. Other agents,
shared transports and tools keep their current configurations.
The legacy Live chat API executes the published configuration after confirmation. The isolated Playground uses private test state. Draft preview validates the proposed configuration in memory. For
prompts the API also returns an offline echo of the system message and a
12-seat Acme request. It never contacts a live model, invokes tools or
writes to chat history.

To publish related edits together, save one draft per component against the
same generation. Send a JSON array of their IDs to
`POST /v1/admin/drafts/publish` (up to 64 IDs). The server checks publish
access for every component and commits a single generation and audit entry.
A stale draft fails the entire operation with HTTP 409. Reload the active
configuration and review the changes before creating replacement drafts.

Custom graph tasks can implement `GraphTask::parameter_limits` to declare
positive integer settings. Each value is the default and maximum. A setting
named `length` appears as `parameter_length` in the step configuration and
as `context.step_parameters["length"]` during execution. Paused runs keep
their original values. Use only public, non-secret settings here.

## SDK and local sync

Keep existing graph constructors for branching. For sequences, chain
WorkflowBuilder::then with typed steps. TypedStep::agent takes a stable step
ID, registration and effect. Use review_if to retain approvals. MessageAgent
binds an agent to channels and on_message registers the workflow. The GTM
[component tree](../apps/examples/gtm-agents/src/agent360_src/) groups
agents, workflows, steps, tools, surfaces and project-specific resources.
The host assembles these components and supplies shared transports. Studio resolves only paths in the
project's explicit source map.

### Browse project components

Open [Project Settings → Diagnostic catalog](http://127.0.0.1:3000/components) in GTM
Studio. Search by name, file, workflow or attached agent. Select a group
to see all entries and bookmark the filtered URL. Open agents, workflows,
steps and tools in their editors. Open an attached agent’s Surfaces tab to review its choices. **Review source** opens an authorized checkout or
explains why writing is unavailable.

Both GTM Compose profiles mount only the project's binding map read-only
at `AGENT360_COMPONENT_ROOT/studio.bindings.json`. The Studio server accepts
the default loopback connection in the local development workspace with
read access. It matches the application name and intersects catalog keys
with the project registry. Only full-catalog readers see source metadata.
The catalog contains file references and public schemas. Reading file contents
requires separate checkout access.
Inline steps use their workflow file. Shared definitions appear once per
origin and version with links to their registrations. Editor counts can
also include SDK components without a project binding.

For a new GTM component, register its typed export in
[project.rs](../apps/examples/gtm-agents/src/agent360_src/project.rs), regenerate
the binding map, then rebuild the harness and refresh Studio.
The map describes source locations without scanning or checking out code.
Without a matching map the editors remain available. For local development
`AGENT360_SOURCE_ROOT` is a fallback when `AGENT360_COMPONENT_ROOT` is unset.

### Component ownership and editing

For a full-catalog local connection, the compiled harness manifest supplies
the browser even if a Docker bind mount cannot be read as a regular file.
Legacy discovery still checks the mounted map. The independent checkout
writer verifies the actual index, files, permissions and review before edits.

Studio and `inspect-sources` use the same `section` field. **Authored components**
groups active definitions including the named storage and memory policies.
**Settings and relationships** shows prompts, assignments and routes.
**System and development** includes loaders, fixtures and recovery records.
Select a section and kind, then search for a source path. Opening a source
and returning preserves the filters. Shared steps show their workflow uses.
Only the authorized checkout determines whether a file can be edited.

For [multiple SDK projects](WORKSPACE_STORAGE.md), configure a trusted CLI,
workspace root, project grants and per-project loopback connections. Choose a
project at sign-in. Switch project signs out of the previous harness. Saved
drafts remain scoped to their original project. Select **Storage** to inspect
the running build's logical roles, permitted adapters, retention and activation
status. **Data tables** shows schema readiness, dependencies and migration
impact. These views expose no business rows or connection settings. A source
review can update Rust declarations. Schema provisioning is a separate host
operation.


New [typed SDK projects](AUTHORING.md#generate-and-check-source-ownership)
generate their version 2 map from the validated project. The optional
`references` field connects catalog entries to declared resources such as
named models and reusable steps. Hashes live in the compiled evidence,
outside the serialized map. Studio continues to read legacy version 1 paths
and the [generated GTM version 2 map](../apps/examples/gtm-agents/studio.bindings.json).
Run the [GTM generation and verification commands](../apps/examples/gtm-agents/README.md#migration-and-verification)
in a trusted checkout. The compiled manifest indexes trigger owners and protected destination spans in the project declaration.

For an existing version 2 integration, give each executable key
one primary file in `components`, and declare its `writers` entry. Use
`resources` for additional project definitions with a positive version, public
schema, references and optional writer. For example, a `skill/research`
resource could own `src/agent360_src/skills/research.json`. Omit the writer
and give a `read_only` reason when no safe transformation exists. Use `system`
for host-managed references without source files. Never include credentials,
resolved connection values or real payloads in a schema, sample or mapped file.

[GTM's build](../apps/examples/gtm-agents/build.rs) hashes the tree and index.
Its [project configuration](../apps/examples/gtm-agents/src/agent360_src/project.rs) verifies those hashes and
supplies `RuntimeSettings.project_sources`. The assembled application exports
`Application::source_manifest()` and validates coverage before catalog writes.
Step schemas use the portable settings file. Every shared owner must be
authorized. The compiled index and checkout must match for local editing.
A changed registration needs a new build. Existing version 1 projects can
still use their original map.

With the **author** role, use **Project Settings → Diagnostic catalog → Review source** for code and
portable JSON. **Agents → Tools**, **Surfaces**, **Settings** and **Versions**
link to the same review process. A version restore prepares settings and
instructions for a previous compatible generation. Unsupported changes,
including a memory implementation change, require a code review. Changes to
store roles need separate migration review. Raw deletion of mapped definitions
is disabled. A prompt-only role retains only its Markdown access.

For GTM, open Triggered Workflows and select the trigger or its destination workflow.
Follow **Review destination** to the same pair in the project declaration.
The trigger settings and workflow logic have their own owner links.
Only the destination token is editable in that review. See
[local writer configuration](AUTHORING.md#explicit-declaration-shorthand).
Add or retire typed declarations in Rust, regenerate the index and rebuild.
Projects still using a legacy registration manifest keep their existing
JSON lifecycle editor. A source review grants no execution permission.

From the root, run `cargo test --locked -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored`
with Node 24 and Git to compare the compiled catalog and writer in disposable
repositories. The review test does not use the running harness.

To check a generated SDK project with the real writer, follow the
[starter instructions](AUTHORING.md#start-a-typed-sdk-project) using the
suggested sibling directory. From `apps/studio-web` run the following.

```sh
starter="$(cd ../../../agent360-starter && pwd -P)"
cargo run --quiet --locked --manifest-path "$starter/Cargo.toml" -- check |
  AGENT360_TEST_STARTER="$starter" AGENT360_TEST_SOURCES=stdin node tests/registered-sources.mts
```

### Git-backed Studio in local Compose

Use a **trusted primary Git checkout**. The root Compose file keeps
both connectors off by default. Unlinked applications retain the existing
catalog publication flow. Linking is explicit. It disables catalog draft writes, publication
and restores on the harness, even if the local writer later becomes unavailable.
A local browser proposal is never a registered project. New Studio-managed
source requires a server-selected repository, project, branch and reviewed map.
No remote, push permissions or hosted service are needed.

Run from the root of the checkout. Substitute the trusted owner and repository
label for your checkout. Select the current branch explicitly. Use the same
Compose project name and any existing network override for all commands.

```sh
export AGENT360_LOCAL_REPOSITORY=local/agent360
export AGENT360_LOCAL_BRANCH="$(git branch --show-current)"
export AGENT360_LOCAL_ROLE=creator
export AGENT360_LOCAL_SETTINGS_BRANCH="$AGENT360_LOCAL_BRANCH"
export AGENT360_STUDIO_LINKED=gtm-agents
studio_compose() {
  docker compose --profile gtm-agents "$@"
}
studio_compose up -d --build --wait example-gtm-agents-studio-web
```

To use the full stack, set `AGENT360_STUDIO_LINKED=full` and run
`docker compose --profile full up -d --build --wait`. Compose automatically
loads the root file and your local network override. Keep these values in the
shell or save literal names in the ignored `.env` file. Compose treats shell
command substitutions there as literal text. Change the grant and recreate the
writer to switch branches. The linked harness keeps direct publishing disabled
even if the writer is unavailable.

Linked mode includes [Connect project](SOURCE_PROVIDERS.md#local-gtm-connector-in-compose)
with one-time host approval. For discovery alone, unset `AGENT360_STUDIO_LINKED`
and set `AGENT360_STUDIO_SOURCE` to the selected profile. When moving to a
different checkout, select a fresh `AGENT360_LOCAL_SOURCE_VOLUME` and approve
the new checkout. Preserve that volume during subsequent builds.

#### Edit an agent through Git

Open **Agents → HR → Settings**. Edit the display name, approved model, maximum
model calls, internal visibility or schemas, then choose **Review diff**.
Check the branch, commit and changed lines. **Back to editing** invalidates the
displayed review. **Cancel** discards the form. **Apply locally** writes only
the reviewed source changes. Rebuild the harness to activate them. Settings by
stage compares the build with the running configuration.

Studio rewrites the literal `LlmAgent::new` display name and emits
`.prefer_profile(...)` for an approved alternate. The original primary stays
available for offline fixtures. GTM and HR keep their call budgets in
`settings/agent-defaults.json`. The configured provider ceiling still applies.
Internal visibility and schema changes use the agent's registered
`settings/studio.json` entry. Studio includes every affected file in the diff.
An unsupported SDK declaration, stale source or absent host grant stays read-only.

The settings-only role uses `AGENT360_LOCAL_BRANCH`. A host can instead add
`AGENT360_LOCAL_SETTINGS_BRANCH` to a prompt or creator setup. That grants
only typed agent settings on the extra branch. The original role and branch
still govern all other edits. A reviewer has no write access.

Starting Studio brings up its dependencies. The ordinary full stack also
includes the tunnel. Keep the existing Studio token private. A local-only
writer has no public port, outbound network, runtime credentials or database
connection. The server checks the numeric loopback origin, session and current
harness grants per request. The private Unix socket is accessible only to the
Studio gateway on its dedicated volume. The checkout's Git metadata and source
map are mounted read-only. Only the example's source tree is mounted writable
on the development writer. Use a checkout writable by the container user.
Never mount an untrusted checkout or store sensitive material in source files.

1. In [Project Settings → Diagnostic catalog](http://127.0.0.1:3000/components), verify the repository,
   project directory, branch, target, commit, environment and running release.
   Build identifies the source inputs to a local build. The deployed commit
   remains unknown until verified deployment provenance is available.
2. Open **Agents → GTM → Instructions**. Compare the running prompt with the
   checkout. Change the Markdown, select **Save draft**, and verify that Git
   is unchanged. **Source** opens the same saved draft. A saved draft survives
   refresh and writer restart. Unsaved edits remain in the browser.
3. Select **Review changes**. Check all owners, files and changed lines against
   the separate list of existing mapped Git changes. **Apply locally** uses a
   single-use review valid for two minutes. It leaves the index and runtime
   untouched. On conflict, refresh source, compare, save against the current
   base and review again. Switching branches isolates the old draft.
4. Inspect and test the checkout. Review the exact diff again before staging or
   committing anything yourself. Studio never stages, commits or pushes.

```sh
git status --short
git diff -- apps/examples/gtm-agents/src/agent360_src/agents/prompts/gtm.md
git diff --cached
studio_compose up -d --no-deps --build --wait example-gtm-agents-harness
```

Reload Studio. Compare the effective instructions, running generation and build
with the checkout. Existing published overrides may still take precedence.
Change the same file in your editor, rebuild, and reload. A saved draft from
the previous base must show a comparison before another apply. For new mapped
files check the untracked list too. To turn off writing while keeping the host
linked, stop only `example-gtm-agents-writer`. The private state volume retains
drafts. Reverting to the unlinked configuration restores catalog publishing.

#### Grants and local boundaries

The GTM demo has one authenticated Studio principal. The operator chooses the
writer role through `AGENT360_LOCAL_ROLE`. Everyone sharing that token has the
same local role. Only a local, full-catalog reader can use the binding.
Writes additionally require the harness author grant and the selected branch.

| Role | Inspect | Local apply | Submit branch / approve review / deploy |
|---|---|---|---|
| `prompt` (default) | Mapped prompt Markdown | Prompt only | None |
| `creator` | Mapped prompts and generated registration diff | Prompts, new modules and their generated registrations | None |
| `settings` | Agent settings and generated diff | Reviewed agent settings only | None |
| `author` | Authorized mapped files and all owners | Markdown, Rust, JSON | None |
| `reviewer` | Authorized sources | None | None |

Review preview is a local comparison. Remote approval, submission and release
grants are separate and unavailable in this writer. A different tenant, project,
application, incomplete owner grants or unverified checkout cannot write.
The writer retains per-actor drafts, reviews and a recovery journal in the private `/state/local.sqlite` volume. Sockets use mode 0600 and the same UID as Studio. The reader has its own state and read-only Git mount. The writer has no network and can change only the mounted source tree. It never gets the Docker socket, harness credentials, model keys or Slack secrets.

An incomplete or incompatible journal blocks further writes. Stop the writer, back up its volume and the checkout, and compare the recovery row with the affected files and adjacent `.studio-*` backups. Reconcile the intended state before restoring a compatible checkpoint. Never commit temporary files or discard the state volume to clear an error.

New SDK source trees can use `agent360_sdk::project::scaffold` and
`agent360_sdk::project::validate`. Register components in Rust, then generate
and check the map in a trusted build. The local GTM binding selects `apps/examples/gtm-agents` and
requires the standard tree. A nonstandard project needs a reviewed host
mapping or migration. The map is an authorization boundary. Only map public
source files and declare every shared owner. Secret detection is defensive,
and cannot prove arbitrary source safe.

From `apps/studio-web` run `node --test tests/checkout.mts` with Node 24+,
`bun test`, `bun run typecheck` and `bun run build`. Test the additive schema
from the root with `psql -X -f apps/studio-web/tests/review-upgrade.sql` against
a disposable PostgreSQL database. The test rolls back its fixture schema.

### Unlinked developer source access

For local SDK development only, run a separate private writer with `agent360 studio connector writer` on the isolated checkout mounts described above. Set `AGENT360_STUDIO_SYNC_WRITER` on the loopback Axum server to its Unix socket. Also set `AGENT360_SOURCE_PROJECT` to the application ID and `AGENT360_DEVELOPER_TOKEN` to the dedicated development Studio token. This requires full catalog and edit access and an unlinked harness. The normal generated stack leaves it disabled. Keep all credentials out of the writer environment.

Source and Sync previews bind the exact change, generation, authenticated session and current Git base. Only a confirmed review can update authorized files. Settings can come from the published version, a registered history revision or a draft. Inspect the unstaged diff and rebuild the harness after applying changes.

## Traces and export

Each accepted root event gets a trace. Distinct messages in one thread have
separate roots. Retries and resumes use persisted correlation. Trusted upstream
context is linked. GTM Compose uses the private Victoria services.
For an application without these services, use **Runs & traces** to inspect local spans. Set
AGENT360_TRACE_CAPACITY from 0 (off) to 100000 spans. Restart or eviction may
leave only the durable run record.

Set OTEL_EXPORTER_OTLP_ENDPOINT to the local collector HTTP base URL and
OTEL_SERVICE_NAME for service identity. The host exports OTLP HTTP/protobuf
spans, structured logs and metrics, flushing on orderly shutdown. Use
agent360_sdk::telemetry for canonical names. Operation and outcome label
operation counts and duration histograms (seconds). Trigger kind labels run
starts (count). Keep run, trace and span identifiers on logs and traces.
Never label metrics with user content, credentials or identifiers.

Regenerate UI constants from the repository root with
`cargo run --locked -p agent360-sdk --example telemetry_catalog > apps/studio-web/src/telemetry.json`.
Run `uv run --with opentelemetry-proto==1.39.0 scripts/check-otel.py` against the debug build for local capture.
Managed provisioning, hosted workspace switching and independent log and
metric queries remain pending.

## Agent settings and workflow calls

For linked projects see [Git-derived settings](GIT_SETTINGS.md) for draft,
checkout, candidate, active and run-pinned values. Publishing directly to the
database is available only to unlinked projects.

An agent with **Internal** enabled rejects surface messages, including Studio
playground requests. Its authorized workflow calls and saved connections remain
available. Agents with no authorized surfaces are internal automatically.
**Model** offers only the application's approved choices for the current provider.
Publish that selection separately. New runs use the published model, while
in-flight runs retain their generation. The server does not change credentials.

The default loop accepts optional **Input schema** and **Output schema** objects.
Leave either blank for ordinary text. When set, the corresponding text must
encode one JSON value. Validation precedes inference and checks the response
before delivery. The local subset requires a root type and supports properties,
required, additionalProperties, items, enum, const, numeric bounds, length
and size limits. Schemas are limited to 16 KiB and 12 nested levels. References,
external resources, patterns and combinators are disabled.

Use `TypedStep::<Input, Output>::structured_agent` for typed workflow JSON.
It calls the existing registration, serializes the input into the agent's text
boundary and parses the result into JSON. Rust contracts still apply. Register
the agent in the application without adding a message route for workflow-only
use. The ordinary string step remains available.

## Workflow inspector and test execution

Select a node to inspect its registered values. Shared agent model changes
apply wherever that agent runs. Step contracts, approval and execution metadata
remain defined in code. Registered webhook URLs use the configured API origin.
Cron and webhook drafts are local to the application, workspace and browser
profile. Drafts never register listeners, schedule work or modify server
configuration. Keep credentials out of drafts.

**Run test** requires execute permission and access to both the workflow and
the step. Developers may explicitly opt a deterministic, side-effect-free
function into testing with `IsolatedStep`. Studio calls the same trusted Rust
function without a workflow host. This is a developer trust boundary, not a
sandbox for arbitrary code. Referenced components, approvals and impure steps
are ineligible. Try the reusable **internal-draft** step with input
`"Demo agenda"` and expected JSON `"Internal draft · Demo agenda"`.

## Published step schemas and component tests

Use **Steps → Settings** for optional input and output JSON Schemas. The
workflow inspector shows the active schemas and links to Step details.
Schemas use the same bounded local subset as agent settings, applied to the
native JSON value. Empty fields keep the registered Rust contracts. The
server rejects conflicts with known primitive and collection types. Custom
Serde deserializers still decide compatibility at runtime. Publication
requires access to every registration and its workflow. **Versions** can
restore an older pair as a draft for publication. New runs use the new
generation. Resumed runs keep their original generation.

**Test** accepts input and optional expected output. Confirm each published agent, model or tool invocation. For isolated agent work use **Playground**. Agent detail also
contains direct model tests. Select the model under **Settings**. Tests of
agents and models can call the configured provider. Use Cargo tests for offline model coverage. The GTM demo opts in the two agents, their models,
`qualify_lead` and the pure `demo-follow-up` workflow. Other projects can
register trusted targets and examples in `RuntimeSettings.studio_tests`
and map model keys to providers in `studio_model_providers`. These tests
require full catalog and execute access. Workflows must consist of pure
nodes with no approvals or component calls. Only allow agents and tools
whose handlers and dependencies are safe for development inputs.

## Triggers and iteration

**Triggers** shows registered triggers individually. User Message is
system-managed. Select a webhook or a schedule to see the registered settings
and linked workflows. With edit access choose **New local draft**. Saving
or deleting a draft affects this browser only. Drafts do not change runtime
registration, dispatch, authentication, listeners or schedules.

Webhook drafts require a unique relative path across visible registrations
and local drafts. Keep the current authentication or plan bearer, HMAC or
API key header authentication. Use only an environment variable reference
such as `env:WEBHOOK_SECRET`. Studio never resolves this reference.

The GTM demo registers Daily Capacity at 09:00 UTC. Choose **Triggers → New local draft → Schedule** to try daily, weekly or monthly wall-clock times with an
IANA time zone, fixed intervals starting immediately, after one interval or
at a chosen date and time, or a delay after completion. Only registered UTC
cron schedules run on the server. The advanced draft editor accepts six
numeric UTC fields, wildcards and wildcard strides.

Select **Reviews** in the batch-follow-up graph to see For Each, the
concurrency bound and the item error policy. **Plan review** links to the
child definition. The collection receives ordered results. See
[For Each](AUTHORING.md#for-each) for the SDK and recovery behavior.

## Create Rust source in Studio

Use **Agents → New agent** or **Triggered Workflows → New triggered workflow**. The workflow action is also on **Definitions**. These actions require an editor or source author with full catalog access and a typed version 2 project. **New local draft** remains a separate browser-only planning option on unlinked projects.

1. For an agent, enter a name, check the suggested ID, select a primary model profile and write instructions. Select tools with matching SDK module names as needed. Provider-only alternate profiles are excluded because offline source builds cannot bind them. Choose Web, Slack or both when registered. Studio generates one message workflow with one reply for all selected surfaces. Leave the selection empty to keep the agent internal.
2. Choose a daily UTC schedule, a verified webhook or a user message. Select **Add step** to extract an event field, format text, call an agent, reuse a compatible project step or request approval. Move steps with the arrow controls. Each result feeds the next step. A field extraction always comes first. A message workflow requires at least one surface, includes the receiving agent and ends with a reply to the originating conversation. Schedules and webhooks can also reuse a complete registered workflow.
3. Choose **Review Rust**. Check the generated modules under `src/agent360_src/`, prompt Markdown, imports and selections in `project.rs`. Never put credentials or real runtime data in instructions. Back to editor keeps your input. Closing the editor retains the form only while the collection remains mounted.
4. For **Apply locally**, use the [development writer](#git-backed-studio-in-local-compose) with `AGENT360_LOCAL_ROLE=creator` or `author` and a matching branch and build. Changes are unstaged. Refresh and review again on conflicts. For **Open pull request**, use a [review-enabled provider](SOURCE_PROVIDERS.md) with explicit creation access. The ordinary GitHub discovery connection is read-only. Manual review lets you copy the files and insert the displayed lines yourself.
5. In the trusted project directory, inspect the source before executing it. Run the following commands with the same features as the deployment. Review and include the generated `studio.bindings.json` with the new files and project declaration. On a remote review, add it to the review branch before merging.

```sh
cargo run --locked -- generate-sources
cargo run --locked -- check-sources
```

These checks run project code outside Studio. Rebuild the host and refresh Studio before creating another change against the updated registration. Verify input contracts, channel configuration, scheduler ticks and execution permissions separately. Applying source never publishes, starts listeners or runs an agent. The templates target the explicit SDK project declaration used by the starter and GTM. Custom module aliases or unsupported layouts can require manual wiring.

## Component collections and settings

Search, filter, sort or switch layouts in each collection. Settings opens first.
Choose Edit settings, then Review and save. Review the diff before publishing
agent settings and step schemas. Publish model changes separately.
For code-owned workflow limits, tool input contracts and binding destinations,
edits are inactive local proposals. Registration in application code is required.
System-managed user messages remain read-only.

Editors can save inactive drafts in all six collections. Browser drafts are scoped by
viewer, workspace, application and collection. Use synthetic inputs without
secrets. Drafts do not change the active counts, install code, dispatch traffic,
or appear as executable graph nodes. A binding draft can select a draft webhook
or schedule and a registered workflow. Trigger settings also retain access to
older local drafts created in workflow views.

### GTM showcase

| Open | What to inspect |
| --- | --- |
| Triggered Workflows → Daily Capacity → Capacity Plan | UTC schedule and sequential range over five days. Test Capacity Plan for 18 slots. |
| Lead Import → Lead Audit | Bounded parallel validation, ordered errors and a summary. An empty batch fails. |
| Discount Request → Discount Review | Percentages up to ten use policy. Higher values wait for demo owner approval. |
| User Message → GTM Flow or HR Flow | Separate agent destinations. GTM Webhook also targets GTM Flow. |
| Triggered Workflows → Definitions → Lead Intake | Qualification tool, routing, GTM agent, child workflow and nurture branch. |
| Demo Follow Up and Batch Follow Up | Named parallel join and bounded iteration over a child workflow. |
| Notification Test → Notification Batch | Fan-out to Notification Delivery. Inspect only unless using an isolated transport. |
| Runs & traces | Inspect recorded outcomes and operations on the connected server. |

The cron registration needs scheduler ticks. The example test advances a synthetic
clock and verifies deduplication. No background worker is required for the test.

### Visual schemas

Choose Edit settings under Agents, Steps, Tools or Workflows. Use the input
and output builders to select a root type. For an object, name each field,
choose its type and mark required fields. For an array, set the item type.
Validation rules include length, size and numeric bounds. Scalar fields can
have allowed values or a constant. JSON mode retains advanced constraints.

The Rust SDK re-exports Schemars as `agent360_sdk::schema` and its
`JsonSchema` derive. See the typed GTM qualification handler for inferred
input and output. Serde deserializes tool inputs and handlers check business
rules. The application uses `jsonschema` for published agent and step
constraints. It rejects external references, patterns, schemas over 16 KiB
and nesting beyond depth 12. Code-owned tool and workflow proposals are
local design drafts. They do not change execution.

### Managed contract fixture

The isolated Bun test in `apps/studio-web/tests/managed.test.ts` exercises a
loopback control plane with an empty project and synthetic releases and traces.
It provisions no infrastructure. Production requires an authenticated tenant
service implementing discovery, scoped grants, durable revision and idempotency
storage, quota enforcement, deployment reconciliation and runtime trace access.

Studio uses `AGENT360_SERVER` as its default connection. Configure optional
named servers with `AGENT360_STUDIO_CONNECTIONS='{"staging":"https://staging.example.org"}'`.
Only add trusted origins. Each switch requires the destination's own Studio
token. The browser remembers the connection name. Named connections cannot
sync source, including loopback tunnels. Managed discovery requires v1
capabilities with managed, authoring and deployment support.

## Built-in messaging steps

Search Steps for Built-in or Stream Reply. Open a definition to inspect versioned uses and availability. Use the text or A2UI JSON preview to compare Web and Slack without dispatching a run. Preview controls are inert. Workflow plans reference the selected SDK definition. Register executable workflows through the SDK.

| Surface | Reply | Notify and Notify Group |
| --- | --- | --- |
| Web | Private or authorized shared conversation, final or negotiated stream | Requires a configured transport |
| Slack | Verified DM or approved shared thread, final | New private roots for linked recipients |

React chat uses shadcn/ui and responsive Tailwind CSS. Slack uses Block Kit with a text summary. Progress events do not stream reply content. Run inspection shows reply mode and audience or ordered child statuses without addresses or action tokens. Check individual outcomes before retrying a partial batch.


GTM and HR share **Generate Response** for generation and **Reply** for chat delivery. The active Steps list groups SDK placements under their built-in definitions. Historical runs retain their original step names. Inspect a completed reply’s `content.text` and `content.a2ui` for two representations of the same answer.

## Workflow controls

In Steps, filter by Built-in or search for Conditional, Switch, Iterator or Collect. Open a definition to see its version and workflow uses. Select a usage to edit that placement. Register targets and maximum bounds in the SDK first. Full catalog access shows the library. Scoped operators need access to the workflow and all its steps to open a control placement.

Try the [SDK examples](../packages/sdk/tests/controls.rs) in a registered graph.

1. In the support workflow, open Conditional and move the urgent predicate above premium with **Up**. Check the fixed Else target. The first true predicate wins.
2. In onboarding, open Switch and enter distinct status values with an explicit Default. A duplicate case blocks saving.
3. In lead enrichment, open Iterator and review the collection pointer, body and continuation. Lower concurrency to one for sequential execution.
4. In the Sales digest, open Collect and check that the result keys are pipeline and renewals. Set one retry if permitted. Only the complete map reaches delivery.

Use **Edit settings**, review the draft and publish with the appropriate grants. Reopen the placement to verify its saved version. Existing runs retain their configuration generation. In Runs, authorized viewers can inspect the selected edge and target, completed item counts, pending approvals, retry attempts and failed branches. No branch payloads appear in these summaries.

### Agent tools

Open **Agents → Tools** to search the shared tool library and inspect where a tool is used. Existing `/tools` links open the same library. Select the **Agents** tab to return to the agent list.

On the **Agents** tab, select an agent and choose **Tools** to see its registered assignments. Choose Enable
or Disable, review the agent and environment, then publish. Only new runs
use the change. See [operator commands and scope](mastra/operators.md).

## Finding a task

Dashboard opens the application overview. Open Agents for instructions, model, memory, tools and surfaces. Open **Triggered Workflows** for registered bindings, then switch to **Definitions**, **Steps** or **Triggers**. A binding opens its own trigger on the same graph. The original /steps, /triggers and /triggered-workflows bookmarks remain valid. Open **Agents → Tools** for reusable tools. Runs & traces opens recorded executions when authorized.

For technical definitions, scoped paths, source review and release controls use Project Settings → Diagnostic catalog (/components). The overview omits internal inventory categories. Source access still requires an authorized mapping and a separate review.

Agent pages share a single row of destinations, including Playground when available, Versions and Where used. The underlined destination is current. In a narrow window use **Agent destination** to switch views. Old agent Source bookmarks open Settings.

Review a mapped prompt in **Instructions**. For linked projects, **Settings → Review agent Rust files** appears when the checkout exposes that mapping. Other authorized mappings appear under **Open source review**. Choose a source component to inspect it. Read access alone does not allow writes. Local changes still require review and a rebuild to take effect.

In unlinked development sessions with source sync, use **Settings → Review developer files** for generation-checked review and save. Opening either review leaves the running deployment unchanged.

## Chat in Playground

Open **Agents → GTM Bot → Playground** or use the shortcut in Agents. Edit the model in Settings and the prompt in Instructions. A new or retried message always uses the configured profile. Start a new thread after the configuration changes.

1. Type a synthetic question, such as “What does Agent360 do for Rust engineers?” Use Shift+Enter for a new line. Press Enter or use the send icon.
2. Review the provider, context window and possible charges. Cancelling the confirmation keeps the message in the composer. Each confirmed send uses a proof for that request. The GTM example grants this option to its authenticated Studio operator with `with_demo_studio_inference()`. Hosts without inference permission or a compatible model show an unavailable message.
3. Follow up in the same private thread. The model sees the agent instructions, this message and a bounded number of prior exchanges. The test cannot call live tools, update production conversations or deliver Slack messages. Tool effects are simulated or blocked. Use the [GTM live check](../apps/examples/gtm-agents/README.md#verify-the-live-sales-conversation) to verify an actual tool execution.
4. Use **View run** beside a reply to inspect its permitted evidence, then **Return to reply**. Use **Stop** to request cancellation. **Retry** starts a new confirmed attempt.
5. Use **Threads** on small screens. New threads have independent history. Delete an idle thread to clear its private data. Opening older comparisons never loads their settings into the composer.

### Agent test API

The Studio gateway uses authenticated POST /v1/admin/agent-tests. Check agent_tests in capabilities first. An older host, a restricted catalog, an internal agent, a missing web route or a missing explicit model test registration cannot start this test. Studio read, execute and preview are required. Draft overrides also require edit. Traces require trace access. The shared developer token represents one principal. Use separate identities for private histories in shared installations.

Use op=list with agent and optional offset to discover limits, permitted models and threads. Create a thread with op=create, then use op=read, delete or fork with agent and thread (fork also takes a branch run ID). Submit includes request with a unique event, current turn count as revision, text, mode (published, draft or compare), optional draft containing instructions and model, optional external flag and optional predecessor retry ID. Stop targets a thread and event. Read the matching stream by POST to /v1/admin/agent-tests/stream with agent, thread, event and cursor starting at zero. A 409 requires reconciliation. A 422 indicates invalid input or limits. No automated downgrade to dispatch is allowed.

The existing harness StateStore holds one separately scoped versioned document per workspace, application, caller and agent. Existing SQLite and PostgreSQL schemas need no DDL. Memory stores lose data on restart. Defaults are 7 days from creation, 20 threads, 100 turns per thread, 8 KiB per input, 4 MiB total per document, one active test per owner and agent, and 30 admitted turns per minute. Expiry is checked on access and pruned on the next successful operation. Apply the same encryption and backup controls as for other private state.

Live clients must request `op=live` with kind `playground`, `message-action` or `component-test` and the exact body after confirmation. The last kind applies to agent, model and tool panels and includes the component key, base generation and input. Pure workflow and step checks retain their existing contract. Send the resulting single-use proof as X-Studio-Confirmation within 90 seconds. Missing or invalid proof returns 428. Use sticky routing for this short-lived challenge. External inference defaults off. A host must separately grant IdentityVerifier::external_test_inference, register an approved provider and confirm the exact external request using op=confirm. Include that proof with op=submit. A changed input or expired grant requires fresh confirmation. Use synthetic data only.

### Selecting a model profile

Open an agent's Settings. Compare profile
names even when provider IDs match. Check token and call bounds, thinking,
and whether evidence covers offline or live use. Standard checks imply no
live verification. Expand **Unavailable profiles** for a reason. If choices
are empty, ask the project owner to review adapter support, grants, evidence
and limits. Reload and start a new thread after a profile revision. Git-linked settings follow
source review and deployment. Unlinked installations require edit, preview
and publish rights for a separate model change.

The disposable acceptance check uses a Compose-only Studio on 127.0.0.1:43612,
a harness with no external network, an inert Gemini configuration, Slack off
and fresh temporary Postgres. After authenticating, pass the page to
`tests/profile-publication-browser.mjs` in Studio Web. It changes only the test
GTM selection from the default to 3.6 Flash, reloads both agents and checks
HR retained its selection. No model call is needed. Run the isolated Playground
browser suite in a separate test project. Pass `allowInference: true` only for a confirmed provider check. Never run publication
tests against a developer database.

## Workspace access

Open an agent’s Settings, a workflow’s Graph or a step and choose **Workspace access**. The panel reads the running source manifest. Agent Settings and workflow Graph omit empty workspace notices. Follow the revision links to the protected owner and review all affected consumers. Git owns mount paths, tool choices, limits and provider requirements. Operators supply actual private roots, executable pins and grants. Access for a particular user or run can be narrower. A missing grant, provider or source prevents use.

Check the staged inputs or verified shared view separately from the file tools. LocalSandbox runs with host authority. Neither opening the panel nor comparing drafts grants live access. Changes require source review, rebuild and deployment. A new revision, caller, operation or input needs fresh confirmation.

For a failed job, open Runs & traces and choose its Sandbox span. Check the parent step, adapter class, timing, byte count, operation and cleanup status. Lease and consumer references are opaque correlation values. Metrics group only bounded operations and outcomes. Verify the deployment binding and provider capabilities on denied access. A reconciliation-required result means check the original receipt and private worker state before releasing scratch or authorizing more work. Never paste raw commands, files or captured frames into logs. Older spans may lack these fields.
