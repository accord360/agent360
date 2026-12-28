# Development guide

Initial Rust workspace for the platform described in [PRODUCT.md](PRODUCT.md).
This is a compiling architectural scaffold, not the completed Phase 1 release.
The product document remains the scope baseline.

See [reviewed publication and migration](REVIEWED_PUBLICATION.md) for Git cutover and recovery.
See [linked run inspection and rollback](RUN_RELEASES.md) for local evidence and reviewed release routing.

## Quick start

Use a stable Rust toolchain supporting edition 2024 (verified with Rust 1.98.1).

Run commands from the repository root.

```sh
cargo run -p agent360-gtm-agents --bin gtm-agents --locked
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

`Cargo.lock` is included for repeatable workspace builds. Packages are unpublished;
the core license remains undecided as specified in PRODUCT.md.

## Launch Studio with the Rust CLI

Build `cargo build --locked -p agent360-cli --bin agent360` and put `target/debug` on your PATH. Existing `agent360 projects` and `agent360 sources` commands keep their SDK contracts. The CLI uses Clap to generate help from its command definitions. Run `agent360 --help`, `agent360 studio setup --help` or `agent360 sources open --help` without Docker.

From the repository root, configure `STUDIO_NPMRC` (defaults to `$HOME/.npmrc`), `GEMINI_API_KEY`, `AGENT360_EXAMPLE_TOKEN` and `AGENT360_COMPOSE_POSTGRES_PASSWORD` in your environment. Use dedicated credentials. Setup does not read a checkout's Compose overrides or source an environment file.

```sh
agent360 studio setup
agent360 studio start
agent360 studio status --json
agent360 studio doctor
```

Setup writes `.agent360/studio/studio.toml` and `docker-compose.yaml` (JSON syntax is valid YAML). Review both before starting. The GTM selector is `gtm-agents`, the application is `gtm-agents-demo`. Studio opens on loopback port 3000 and the public API on 8000. Use the private harness Studio token from its state volume. Setup reserves independent volumes. It does not migrate the existing stack. If ports are occupied use `--studio-port 3100 --api-port 8100` at setup. Keep setup directories and credential material private.

```sh
agent360 studio setup --path "$HOME/dev/team studio" --monorepo-root . --project gtm-agents
agent360 studio start --path "$HOME/dev/team studio"
```

Repeat `--project ID` to select several authorized applications. A start override may narrow this selection. Other containers remain running. Use `--update` with the intended options to change an intact setup after reviewing the selection. Preserve edited or interrupted output and choose a new path if the CLI cannot recover it. Declared workspaces require the [workspace grants](WORKSPACE_STORAGE.md). Leave Slack off by default, select `--slack socket` for outbound connections or `--slack http` for the policy-restricted tunnel. Supply the GTM Slack variables from the example guide and, for HTTP, `NGROK_AUTHTOKEN` and the public HTTPS origin. Never run two consumers against the same Slack app.

Standalone SDK packages need a v2 map, `src/agent360_src/project.rs` and a launch recipe. For external roots build the trusted Studio image once from Agent360 with `docker build --secret id=studio-npmrc,src="$HOME/.npmrc" -f apps/studio-web/Dockerfile -t agent360-studio:local .`. The harness must contain curl, implement the private admin socket, and listen on the declared internal port.

```toml
[package.metadata.agent360.studio]
version = 1
dockerfile = "Dockerfile"
port = 3600
health = "/health"
admin = "/studio-ipc/admin.sock"
services = ["postgres", "victoria"]
config = ["MODEL_KEY"]
```

Use either a project-relative Dockerfile or `image` pinned by SHA-256. Supported services are PostgreSQL and the Victoria stack. Additional inputs use `AGENT360_<PROJECT>_<NAME>` with uppercase project IDs and underscores. The harness receives each input by its declared name. Project build instructions execute only at start. Review untrusted build contexts first.

## Pre-commit checks

The repository-local `.githooks/pre-commit` hook checks formatting, runs Clippy
with warnings treated as errors, and runs the workspace tests. It stops on the
first failure and does not rewrite files or stage changes. Checks cover the
working tree; stage the verified changes before committing.

Install the required components if your Rust toolchain does not include them:

```sh
rustup component add rustfmt clippy
```

Activate the hooks for each clone from the repository root:

```sh
git config --local core.hooksPath .githooks
```

This selects this repository's hooks directory, replacing any previous local
`core.hooksPath` setting. The initial working checkout has hooks enabled; each
new clone needs this activation because Git configuration is not committed.

Run the same checks manually, even before Git initialization:

```sh
./.githooks/pre-commit
```

If formatting fails, run `cargo fmt --all`, review and stage the changes, then
retry. Dependencies must be available in Cargo's cache or fetched on the first
run. `Cargo.lock` and example environment files remain trackable; local secrets,
runtime data and build output are ignored.

## Workspace boundaries

At the repository root, `apps/` contains Studio and runnable examples. Reusable
code lives in `packages/`, and packages have no dependencies on app crates.
`packages/adapters/src/incoming/cli.rs` owns terminal hosting and commands;
`packages/adapters/src/incoming/api/` owns the Axum API and Slack ingress;
`packages/adapters/src/outgoing/slack_web.rs` owns Slack Web API delivery.
Shared Slack contracts live in `src/slack.rs`; SDK-provided process startup lives in
`packages/adapters/src/bootstrap/`. The SDK exposes `api`, `cli`, `incoming`, `outgoing` and `slack`.
The host CLI lives in `apps/cli`. The standalone Studio transport lives in `apps/studio-api`.

| Crate | Responsibility in this scaffold |
| --- | --- |
| `agent360-core` | Provider-independent message/model/tool contracts, typed tools, Executor, run records, storage interface and errors |
| `agent360-sdk` | Public authoring facade exposing adapter-owned bootstrap and application APIs |
| `agent360-macros` | Function-attached authoring attributes and compatibility macro implementations |
| `agent360-adapters` | Bootstrap, incoming API/CLI, outgoing service clients and transport lifecycle |
| `agent360-runtime` | Executor-based lifecycle and bounded checkpointed graph execution |
| `agent360-application` | Application registry, typed settings and dispatch across workflow and executor contracts |
| `agent360-storage` | Memory, SQLite and PostgreSQL run/state adapters |
| `agent360-providers` | OpenAI, Anthropic and Gemini HTTP adapters plus deterministic Echo fixture |
| `agent360-gtm-agents` | GTM/HR application with live Gemini and test-only fixtures |
| `agent360-studio` | Connection and run view data alongside the [React Studio](STUDIO.md) application |

Core provides the neutral executor and storage contracts. The application layer
builds the registry and dispatch policies over those contracts and the runtime.
It includes a bounded model/tool executor used when an application registers a
standard agent. Adapter bootstrap composes application, storage and concrete transports and coordinates
preflight, storage and process startup. Adapters retain transport lifecycles. The
API dispatches through the application layer. The SDK exposes the public
types and methods from application and adapters. Providers and storage keep
their lower-level boundaries. Studio references the SDK's API route contract
and does not write to storage.

See [CORE.md](CORE.md) for default and custom authoring paths, source migration,
and tests. [APPLICATION.md](APPLICATION.md) covers named application composition
and shared adapter state. The [OpenSpec design](../openspec/changes/archive/2026-11-29-harness-neutral-core/design.md)
contains package and run-sequence diagrams.

## Phase-one scope and next steps

Implemented here: independent core/default agent execution paths, typed application registration,
bounded Rust/Python/model/agent/tool/nested workflow graphs, explicit routes/parallel
joins, target-aware trigger dispatch, caller-scoped conversations, tool history,
explicit long-term writes, runtime users/surface accounts, SQLite/PostgreSQL state,
approval/restart inspection and caller-installed structured telemetry. See
[APPLICATION.md](APPLICATION.md) for ownership and exact public API.

The SDK exposes the adapter-owned `ApiConfig` to `app.start_api(config).await`; this starts
Axum and the configured ingress. `app.start_cli(config)` reuses the same application
for local terminal commands. The [GTM agents app](../apps/examples/gtm-agents/README.md)
shows both modes and Compose.

SDK starter and GTM tests need no credentials. OpenAI, Anthropic and Gemini
implement the common synchronous model interface; see [PROVIDERS.md](PROVIDERS.md)
for configuration, inference controls, source migration and offline acceptance.
Custom providers can implement [native deltas](PROVIDERS.md#native-provider-deltas).
Built-in HTTP token streaming, forced interruption of custom code, distributed leases/workers and the managed
control plane are not implemented. SSE streams committed execution events plus separate transient agent-status
frames during live chat. Slack uses native thinking status with separate final answers; CLI activity uses stderr; see [PROVIDERS.md](PROVIDERS.md#visible-activity-during-chat). Process tasks
are trusted code, not a sandbox. External effects require application-enforced
idempotency or explicit reconciliation. DB adapters do not prove production
failover or arbitrary exactly-once side effects. Native Slack HTTP Events,
Socket Mode and the shared Web API reply client have local protocol coverage.
The offline example remains credential-free. See [live Slack acceptance](ACCEPTANCE.md#live-slack-acceptance).
MCP currently accepts a supplied narrow tool adapter, not a full protocol client.

[Studio](STUDIO.md) runs separately as a React web client. Studio never owns execution storage. Runtime storage contains execution payloads
and minimal identity links; the host owns authentication/business profiles and
must configure storage access and retention. Memory writes are off by default.

There are no Rig or LangChain dependencies. No cloud account is required.

## Spec-driven development

See [OPENSPEC.md](OPENSPEC.md) for OpenSpec tooling, the six shared workflow skills
used by OpenCode, and artifact validation. Project constraints are configured in
`openspec/config.yaml` at the repository root. The implemented changes `harness-neutral-core` and `application-registry` cover
the synchronous foundation and named application composition, without implying a
completed product phase.

## Additional verification

```sh
cargo run -p agent360-gtm-agents --bin gtm-agents --locked -- start-cli help
openspec validate --all --strict --json --no-interactive
```

`packages/adapters/tests/platform.rs` exercises real local HTTP/SSE, scoped dispatch,
retry tool history, routing, approval and SQLite reopen. The PostgreSQL test is
ignored unless explicitly run against a disposable instance:

```sh
AGENT360_TEST_POSTGRES='host=127.0.0.1 port=5432 user=... password=... dbname=...' \
  cargo test -p agent360-adapters --test platform --locked -- --ignored
```

Local tests exercise native Slack Socket Mode and HTTP fixtures. The GTM Compose
stack starts the current Rust API with private PostgreSQL storage, defaults its
GTM/HR models to Gemini Flash-Lite (requires GEMINI_API_KEY), and offers an
opt-in ngrok profile for signed HTTP callbacks. See the GTM README for commands.

## Scheduled harness fan-out

[FANOUT.md](FANOUT.md) documents the opt-in cron-to-parent-to-delivery-child fixture,
including bounded execution, independent retries, SQLite recovery and scoped
inspection. It uses only local delivery captures and enables no live schedule.

### GTM profiles

GTM project.rs binds the Gemini client and primary ID using SDK `ModelBinding`. Each agent has a separate test double. Both opt into shared Gemini defaults
and explicitly approve the two host-only alternatives listed in project.rs.
Model choices use the same reviewed path for GTM and HR but remain independent.

```sh
cargo test --locked -p agent360-gtm-agents --test terminal
cargo test --locked -p agent360-gtm-agents --bin gtm-agents
cargo run --locked -p agent360-gtm-agents -- check-sources
```

For Cargo and Compose, supply `GEMINI_API_KEY` separately and override the primary
ID via `AGENT360_EXAMPLE_MODEL`. Only the default 3.5 Flash-Lite opts into
Minimal thinking. The approved alternative is 3.6 Flash.
The host caps both agents at four calls and 1024 output tokens while the project
allows up to eight calls. The configuration tests use an inert local API key
and inspect options without making a provider request. Regenerate source
metadata after changing the inventory.

### Studio launch checks

`studio start` verifies the saved configuration, host grants, required environment variables, ports and the selected dependency graph before launching Docker Compose. Run `studio status` for the saved services and local URLs. Run `studio doctor` to also check inputs, source identity, port ownership and Compose validation. Both support `--path DIR --json`. The result contains `ok`, `stack`, `studio`, `projects`, `services` and `other_services` when the stack can be inspected. Invalid inputs return `ok: false` with an error. Unavailable or unhealthy services return a nonzero exit status. A subset launch leaves other services alone. Repeating start without selectors restores the saved defaults.

For agent settings alone, use `AGENT360_LOCAL_ROLE=settings` with `--linked settings` and the matching branch and repository below. See [reviewing an agent diff](STUDIO.md#edit-an-agent-through-git) for the root Compose setup.

To grant source creation explicitly, export `AGENT360_LOCAL_ROLE=creator`, `AGENT360_LOCAL_BRANCH` and `AGENT360_LOCAL_REPOSITORY` on the trusted host. Pass matching `--linked creator --branch "$AGENT360_LOCAL_BRANCH" --repository "$AGENT360_LOCAL_REPOSITORY"` to setup. The Docker VM must be able to mount the checkout. A generated stack uses `docker compose -f /path/to/setup/docker-compose.yaml exec -T studio agent360 studio approve-source CODE` for a local source approval. See [Axum settings](STUDIO.md#axum-transport-and-local-development) for development and rollback.
