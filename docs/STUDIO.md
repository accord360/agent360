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

Open **Workflows → Qualify Lead → Where used**. Follow the GTM tool or the
Lead Intake step. The same workflow can have different mappings and review
rules in each place. From the caller choose a tool or step, search by purpose,
then choose a new or existing placement. Preview the input mapping, alias and
result. Confirm which caller would change before opening the source.
The preview is temporary. It does not generate Rust or change deployment.
Apply the intended edits in the caller's source through the usual Git review.
To change the definition itself, first review all its consumers. Recheck
mappings after a revision change. Playground tests supported drafts only.

Open **Workflows → Access** for execution policy and **MCP Servers** for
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
Feature UI and its styles live under `src/components`. Use `src/api` for
typed calls and server functions. Only the server gateway owns the session
map, origin checks and application transport. Keep source access helpers
in server-only modules. Vite regenerates the router tree.

See [observability](OBSERVABILITY.md) for Dashboard metrics and run diagnostics.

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
session cookie. Source writing stays disabled in the Compose build.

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
for remote servers. For a production build run `bun run build` and then
`HOST=127.0.0.1 PORT=3612 bun run start`. Deploy the whole .output directory
as a unit. Keep each running process on its own immutable copy so rebuilding
cannot remove stylesheets or scripts referenced by a live preview.

## Review a change

The example grants full access to its local Studio token. Custom hosts implement
IdentityVerifier::studio_access to grant catalog access, optionally restrict
component keys, and authorize editing, preview, publication, execution and
tracing independently. Chat authorization alone grants no Studio access.

The dashboard uses the authorized catalog for component counts and shortcuts.
Open a workflow or tool to inspect its configuration. Live chat requires execute access. The agent Playground also requires preview and full catalog access. With trace access you can open a recent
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

For direct chat, open **Agents**, select an agent and choose **Live chat**. This tab
requires execute access. The selected agent receives web messages on a single
thread until you start a new conversation or leave the detail page. The visible
transcript lives in the current page. Starting over does not erase stored runs.
Retry reuses the original event ID. Messages use the published configuration
and can invoke real tools. Studio does not mirror them to Slack.

**Appearance** offers a dark mode switch and shared palettes including Accord360.
The browser remembers both choices. Choose **Use system setting** to follow OS changes.

## Explore workflows

**Triggered Workflows** lists authorized registrations. Each row shows a
trigger, its destination workflow and the addressed agent for a user message.
Open a row for binding Settings, then Graph to see exactly that trigger and the destination workflow. Use Open workflow for the definition. In the demo, the GTM user
message and GTM webhook both open GTM Flow. The HR message opens HR Flow,
and Notification Test opens Notification Batch. This view shows registration,
not current surface availability. Local trigger drafts are excluded. Use
**Workflows** to see all definitions, including nested workflows.

Open **Workflows**, select a definition and choose **Graph** for Start through End without triggers. React Flow provides pan, zoom and fit
controls. ELK arranges the registered transitions in a browser worker. Select
a node or use **Inspect step** to see destinations and open the linked agent,
tool or workflow. **Step details** shows the registered configuration.
Open **Steps** in the main sidebar to search definitions by name or workflow.
**Where used** links each authorized registration to its graph. Declare the same
stable ID with `TypedStep::definition` or `StepDefinition::new` for implementations
that belong together. Each definition version appears once. Unnamed registrations
stay separate even when local node names match. Tests use the selected registration. Add executable steps in application code.
Studio has no executable step creation API.

## Add a surface

Select **Agents**, open the agent and choose **Surfaces**. Shared transports
remain in the server catalog. Choose Enable or Disable on the connection,
review the change and publish it. Other agents using the same channel keep
their current settings.

On agent detail, the **Surfaces** tab lists existing attachments separately
from destinations available to add. GTM starts with Web and Slack attached.
HR starts with Web only and has no permission to attach Slack. Both examples
therefore show an unavailable Add surface action by default.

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
`binding/["sales","sales-slack"]`. Select **Add surface**, choose a destination,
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
steps and tools in their editors. Open an attached agent’s Channels tab to review its choices. **Review source** opens an authorized checkout or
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
portable JSON. **Agents → Tools**, **Channels**, **Settings** and **Versions**
link to the same review process. A version restore prepares settings and
instructions for a previous compatible generation. Unsupported changes,
including a memory implementation change, require a code review. Changes to
store roles need separate migration review. Raw deletion of mapped definitions
is disabled. A prompt-only role retains only its Markdown access.

For GTM, open Workflows and select the trigger or its destination workflow.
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

Use a **trusted primary Git checkout**. Both normal profiles keep source browsing
read-only. They still support the existing catalog publication flow for unlinked
applications. Linking is explicit. It disables catalog draft writes, publication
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
export AGENT360_LOCAL_ROLE=prompt
studio_compose() {
  docker compose -f docker-compose.yaml -f docker-compose.studio-local.yaml --profile gtm-agents "$@"
}
studio_compose up -d --build --wait example-gtm-agents-studio-web
```

The override also enables [Connect project](SOURCE_PROVIDERS.md#local-gtm-connector-in-compose) with one-time host approval. To enable discovery alone, use the read-only `docker-compose.studio-source.yaml` override.

This uses the existing GTM stack and its environment (including Slack HTTP
configuration). The same override works with `--profile full`. Starting the
selected service brings up its dependencies. The ordinary full stack also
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
| `author` | Authorized mapped files and all owners | Markdown, Rust, JSON | None |
| `reviewer` | Authorized sources | None | None |
| `operator` | Registered catalog | None | None |

Review preview is a local comparison. Remote approval, submission and release
grants are separate and unavailable in this writer. A different tenant, project,
application, incomplete owner grants or unverified checkout cannot write.
The writer stores vetted source drafts and temporary recovery data privately in
its own SQLite volume. Shared review and audit metadata contain identifiers,
hashes, outcomes and times only. The additive PostgreSQL schema does not make
the runtime catalog a source editor. Recovery preserves a concurrently edited
output and its backup for manual reconciliation when rollback is unsafe.
Stop the writer before inspecting a conflicting checkout and its adjacent
`.studio-*` backups. Do not commit temporary files.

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

Start a writable local API as above. In a private shell, export
`AGENT360_DEVELOPER_TOKEN` with the same value as your authorized Studio token.
Use a trusted checkout with no secrets in registered files. Start from the
repository root and use a canonical absolute path.

```sh
export AGENT360_SOURCE_ROOT="$(cd apps/examples/gtm-agents && pwd -P)"
export AGENT360_SOURCE_SYNC=1
```

Both services must use numeric loopback hosts. The current local workspace
must be tenant `local`, environment `development` and project `default`
(or the explicit `AGENT360_SOURCE_PROJECT`). The API must grant edit and full
catalog access. Production builds exclude the writer.

The project supplies [studio.bindings.json](../apps/examples/gtm-agents/studio.bindings.json).
Set `version` to 1, `project` to the registered application name and
`components` to a map of catalog keys to relative paths under `src/`.
A connected application
must also expose the Studio admin API. For a step use its exact registration
key, including the JSON pair of workflow and node names. Grant only files
safe to disclose in full. The server checks real paths, links, file size and
common credential patterns. Pattern checks cannot identify every secret.

* **Source** opens registered Rust and Markdown files. Editing a shared file
  changes the entire file, including other functions in it. Review the diff
  and confirm within 60 seconds. Source changes require a manual rebuild.
* **Sync to code** compares active component settings or a reviewed draft
  with source defaults. Prompts map to Markdown. Projects that register
  `configuration/defaults` must supply a formatted JSON object and load it
  into `RuntimeSettings.source_defaults` as GTM does with
  `src/agent360_src/settings/studio.json`.
  It stores component-level overrides for agent settings, schemas, selected
  models, surface and tool bindings and versioned step schemas. Keep the
  provider and allowed models compatible with the target environment.
* An intervening source edit or catalog generation invalidates confirmation.
  Copy unsaved edits before reloading. Check the Git diff and rebuild manually.
  Existing published overrides remain subject to catalog reconciliation.
  Studio never executes, commits or deploys edited code.
* Workflow topology, approvals and handler logic are registered in code.
  Browser plans stay local until explicitly imported in a linked checkout.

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
and linked workflows. With edit access choose **Create local draft**. Saving
or deleting a draft affects this browser only. Drafts do not change runtime
registration, dispatch, authentication, listeners or schedules.

Webhook drafts require a unique relative path across visible registrations
and local drafts. Keep the current authentication or plan bearer, HMAC or
API key header authentication. Use only an environment variable reference
such as `env:WEBHOOK_SECRET`. Studio never resolves this reference.

The GTM demo registers Daily Capacity at 09:00 UTC. Choose **Triggers → Create new → Schedule** to try daily, weekly or monthly wall-clock times with an
IANA time zone, fixed intervals starting immediately, after one interval or
at a chosen date and time, or a delay after completion. Only registered UTC
cron schedules run on the server. The advanced draft editor accepts six
numeric UTC fields, wildcards and wildcard strides.

Select **Reviews** in the batch-follow-up graph to see For Each, the
concurrency bound and the item error policy. **Plan review** links to the
child definition. The collection receives ordered results. See
[For Each](AUTHORING.md#for-each) for the SDK and recovery behavior.

## Component collections and settings

Search, filter, sort or switch layouts in each collection. Settings opens first.
Choose Edit settings, then Review and save. Review the diff before publishing
agent settings and step schemas. Publish model changes separately.
For code-owned workflow limits, tool input contracts and binding destinations,
edits are inactive local proposals. Registration in application code is required.
System-managed user messages remain read-only.

Editors can use Create new on all six collections. Browser drafts are scoped by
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
| Workflows → Lead Intake | Qualification tool, routing, GTM agent, child workflow and nurture branch. |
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

Open an agent’s Tools tab to see its registered assignments. Choose Enable
or Disable, review the agent and environment, then publish. Only new runs
use the change. See [operator commands and scope](mastra/operators.md).

## Finding a task

Dashboard opens the application overview. Open Agents for instructions, model, memory, tools and surfaces. Open Workflows for Definitions, Steps, Triggers or Triggered Workflows. A binding opens its own trigger on the same graph. The original /steps, /triggers and /triggered-workflows bookmarks remain valid. Tools lists reusable tools. Runs & traces opens recorded executions when authorized.

For technical definitions, scoped paths, source review and release controls use Project Settings → Diagnostic catalog (/components). The overview omits internal inventory categories. Source access still requires an authorized mapping and a separate review.

## Try a draft safely

For a repeatable walkthrough use a disposable GTM stack with live Gemini, synthetic prompts, Slack disabled and a fresh database. Use an authorized Studio identity. Supply the Gemini key only to the server. Model calls may incur charges.

1. Open **Agents → GTM Bot → Playground**. The Playground button in the Agents collection opens the same view. Check the agent, environment, Published selection, **Offline fixture** and **Mock tools**. On a narrow screen, open **Test details** for version and instructions.
2. Choose **Try the qualification example** and send it. Northwind Demo has 12 seats and a USD 600 monthly budget. Inspect the reply for one mocked qualification. No lead is created.
3. Send **What is the next step?**. The scripted Published reply asks for the seat count again. Open **Inspect**, then **Request context** and **Test memory**. The earlier exchange and verified count are present. The test completed, and its diagnostic explains why the simulated answer was unhelpful.
4. Choose the same suggestion, switch to **Compare**, add **Reuse the verified seat count** and expand **Review differences**. Send once. Both branches start with the same limited history and private facts. Published repeats the question and Draft uses the 12 seats. A failed branch keeps the other result available. Choose **Continue from** a completed side to create a new thread using that answer.
5. Select **View run details** and **Return to reply**. Reload to check the selected side. The inspector always describes the selected reply. The mode controls describe the next send. Use **Load tested draft** to restore a previous edit. Unsent edits live only in this page.
6. **Open in editor** hands edits to the existing review flow. On linked projects review the mapped file with **Use tested instructions** when authorized. Check the Git diff before any write. Existing draft protections, model permissions and release checks still apply. Changing the active version makes older threads read-only for further execution. Start a new thread against the new baseline.
7. Use **New thread** for an independent conversation or **Delete thread** to remove an idle test. Enter sends, Shift+Enter inserts a line, and Escape dismisses the history or details sheet. **Stop** requests cancellation. An already accepted provider call might still finish and incur charges. Reconnect resumes observation. Retry starts a new attempt with the current settings.

This is an instruction-sensitive synthetic regression, independent of the actual GTM workflow. The ordinary offline probe displays an excerpt of the effective instructions and echoes the test input. It does not predict a live model's response. The test executor has no production tool handlers, action tokens, delivery callbacks or access to live conversation memory. It supports a bounded conversation prefix and declared synthetic facts. It cannot simulate arbitrary custom processors or reproduce a live Slack incident.

The isolated run link opens a private record under Runs & traces. Its measured spans, stage events, effective settings, history and any available usage belong to the test. Live workflow runs and aggregate metrics remain separate. A stream sends committed snapshots with a sequence per turn. A gap replaces the previous snapshot. Individual partial chunks are transient. A schema-constrained answer stays buffered through validation. Expired or deleted data cannot be restored from this link.

Enable the SDK model test registration (`.test_model()`), a default-loop agent with a permitted web binding, the host's test provider mapping and a StateStore. Optionally declare a trusted scenario in `RuntimeSettings.test_scenarios`. Treat fixture inputs and results as operator-visible synthetic data. Only approved model choices and instructions can be overlaid. External inference is a separate host opt-in. It sends the effective instructions, retained prefix and current input to the registered provider once per side with up to 1,024 output tokens per request. Provider charges and nondeterminism apply. A test turn has a 60-second deadline. An uncertain attempt becomes interrupted on access after the deadline. Never automatically retry a paid call.

See the [browser walkthrough and evidence](STUDIO_PLAYGROUND_ACCEPTANCE.md) for the verified fixture, safeguards and comparison limits.

### Agent test API

The Studio gateway uses authenticated POST /v1/admin/agent-tests. Check agent_tests in capabilities first. An older host, a restricted catalog, an internal agent, a missing web route or a missing explicit model test registration cannot start this test. Studio read, execute and preview are required. Draft overrides also require edit. Traces require trace access. The shared developer token represents one principal. Use separate identities for private histories in shared installations.

Use op=list with agent and optional offset to discover limits, permitted models and threads. Create a thread with op=create, then use op=read, delete or fork with agent and thread (fork also takes a branch run ID). Submit includes request with a unique event, current turn count as revision, text, mode (published, draft or compare), optional draft containing instructions and model, optional external flag and optional predecessor retry ID. Stop targets a thread and event. Read the matching stream by POST to /v1/admin/agent-tests/stream with agent, thread, event and cursor starting at zero. A 409 requires reconciliation. A 422 indicates invalid input or limits. No automated downgrade to dispatch is allowed.

The existing harness StateStore holds one separately scoped versioned document per workspace, application, caller and agent. Existing SQLite and PostgreSQL schemas need no DDL. Memory stores lose data on restart. Defaults are 7 days from creation, 20 threads, 100 turns per thread, 8 KiB per input, 4 MiB total per document, one active test per owner and agent, and 30 admitted turns per minute. Expiry is checked on access and pruned on the next successful operation. Apply the same encryption and backup controls as for other private state.

Live clients must request `op=live` with kind `playground`, `message-action` or `component-test` and the exact body after confirmation. The last kind applies to agent, model and tool panels and includes the component key, base generation and input. Pure workflow and step checks retain their existing contract. Send the resulting single-use proof as X-Studio-Confirmation within 90 seconds. Missing or invalid proof returns 428. Use sticky routing for this short-lived challenge. External inference defaults off. A host must separately grant IdentityVerifier::external_test_inference, register an approved provider and confirm the exact external request using op=confirm. Include that proof with op=submit. A changed input or expired grant requires fresh confirmation. Use synthetic data only.

### Selecting a model profile

Open an agent's Settings or the Playground instructions panel. Compare profile
names even when provider IDs match. Check token and call bounds, thinking,
and whether evidence covers offline or live use. Standard checks imply no
live verification. Expand **Unavailable profiles** for a reason. If choices
are empty, ask the project owner to review adapter support, grants, evidence
and limits. Reload and start a new thread after a profile revision. Preserve
your draft instructions, select a current profile and compare again before
reviewing. An isolated comparison never publishes. Git-linked settings follow
source review and deployment. Unlinked installations require edit, preview
and publish rights for a separate model change.

The disposable acceptance check uses a Compose-only Studio on 127.0.0.1:43612,
a harness with no external network, an inert Gemini configuration, Slack off
and fresh temporary Postgres. After authenticating, pass the page to
`tests/profile-publication-browser.mjs` in Studio Web. It changes only the test
GTM selection from the default to 3.6 Flash, reloads both agents and checks
HR retained its selection. No model call is needed. Run the isolated Playground
browser suite in a separate fixture-mode project. Never run publication
tests against a developer database.

## Workspace access

Open an agent’s Settings, a workflow’s Graph or a step and choose **Workspace access**. The panel reads the running source manifest. A deployment without a selected workspace shows an empty state. Follow the revision links to the protected owner and review all affected consumers. Git owns mount paths, tool choices, limits and provider requirements. Operators supply actual private roots, executable pins and grants. Access for a particular user or run can be narrower. A missing grant, provider or source prevents use.

Check the staged inputs or verified shared view separately from the file tools. LocalSandbox runs with host authority. Neither opening the panel nor comparing drafts grants live access. Changes require source review, rebuild and deployment. A new revision, caller, operation or input needs fresh confirmation.

For a failed job, open Runs & traces and choose its Sandbox span. Check the parent step, adapter class, timing, byte count, operation and cleanup status. Lease and consumer references are opaque correlation values. Metrics group only bounded operations and outcomes. Verify the deployment binding and provider capabilities on denied access. A reconciliation-required result means check the original receipt and private worker state before releasing scratch or authorizing more work. Never paste raw commands, files or captured frames into logs. Older spans may lack these fields.
