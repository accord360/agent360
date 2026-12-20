# Development guide

Initial Rust workspace for the platform described in [PRODUCT.md](PRODUCT.md).
This is a compiling architectural scaffold, not the completed Phase 1 release.
The product document remains the scope baseline.

## Quick start

Use a stable Rust toolchain supporting edition 2024 (verified with Rust 1.98.1).

Run commands from the repository root.

```sh
cargo run -p agent360-echo-agent --bin agent360 -- --help
cargo run -p agent360-echo-agent --bin agent360 -- demo "Hello, Agent360"
cargo run -p agent360-gtm-agents --bin gtm-agents --locked
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The demo needs no credentials, network service, account or telemetry. Its fixture
provider requests a typed `echo` tool; the agent loop validates the JSON through
Serde, invokes the tool and returns a final response. The runtime records queued,
running and succeeded/failed events. The CLI reads back the snapshot through the
API facade and prints JSON. Records disappear when the process exits. Run IDs in
the demo are fixed because every invocation creates a fresh store.

`Cargo.lock` is included for repeatable workspace builds. Packages are unpublished;
the core license remains undecided as specified in PRODUCT.md.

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
The redundant standalone CLI and server crates have been removed.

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
| `agent360-echo-agent` | Credential-free `agent360 demo`, CLI/API launch and relocated end-to-end checks |
| `agent360-gtm-agents` | GTM/HR application with offline fixtures and configured low-cost Gemini path |
| `agent360-studio` | Connection settings and run summary view data for the future React client; library only |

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
shows both modes and Compose; the [workflow lab](../apps/examples/workflow-lab/README.md)
shows Python, parallel joins, a custom loop and approval across process restarts.

The default fixture still needs no credentials. OpenAI, Anthropic and Gemini
implement the common synchronous model interface; see [PROVIDERS.md](PROVIDERS.md)
for configuration, inference controls, source migration and offline acceptance.
Token streaming, forced interruption of custom code, Studio UI, distributed leases/workers and the managed
control plane are not implemented. SSE streams committed execution events plus separate transient agent-status
frames during live chat. Slack uses native thinking status with separate final answers; CLI activity uses stderr; see [PROVIDERS.md](PROVIDERS.md#visible-activity-during-chat). Process tasks
are trusted code, not a sandbox. External effects require application-enforced
idempotency or explicit reconciliation. DB adapters do not prove production
failover or arbitrary exactly-once side effects. Native Slack HTTP Events,
Socket Mode and the shared Web API reply client have local protocol coverage.
The offline example remains credential-free. See [live Slack acceptance](ACCEPTANCE.md#live-slack-acceptance).
MCP currently accepts a supplied narrow tool adapter, not a full protocol client.

Studio is planned as a React web client. The current library provides view data only. Studio never owns execution storage. Runtime storage contains execution payloads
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
cargo run -p agent360-workflow-lab --locked -- help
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
