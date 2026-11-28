# Development guide

Initial Rust workspace for the platform described in [PRODUCT.md](PRODUCT.md).
This is a compiling architectural scaffold, not the completed Phase 1 release.
The product document remains the scope baseline.

## Quick start

Use a stable Rust toolchain supporting edition 2024 (verified with Rust 1.98.1).

Run commands from the repository root.

```sh
cargo run -p agent360-cli -- --help
cargo run -p agent360-cli -- demo "Hello, Agent360"
cargo run -p agent360-sales-agent --bin sales-agent --locked
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The demo needs no credentials, network service, account or telemetry. Its fixture
provider requests a typed `echo` tool; the owned harness validates the JSON through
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

At the repository root, `apps/` contains CLI, server and Studio application packages. `packages/` contains
reusable libraries. CLI and examples have executables; server and Studio remain
libraries; the server library now supplies Axum startup and Studio still has no window.

| Crate | Responsibility in this scaffold |
| --- | --- |
| `agent360-core` | Harness-independent message/model/tool contracts, typed tools, Executor, run records, storage interface and errors |
| `agent360-sdk` | Typed registry, triggers, conversation/memory policy and startup entry points |
| `agent360-harness` | Owns Agent configuration, bounded model/tool loop and default Executor adapter |
| `agent360-runtime` | Harness-neutral lifecycle and bounded checkpointed graph execution |
| `agent360-storage` | Memory, SQLite and PostgreSQL run/state adapters |
| `agent360-providers` | Deterministic echo fixture implementing the provider boundary |
| `agent360-server` | Application facade, Axum API, SSE and selectable Slack adapters; host controls identity |
| `agent360-cli` | `agent360 demo` and help; application composition and end-to-end checks |
| `agent360-sales-agent` | Runnable offline `sales-agent` application showing the public root |
| `agent360-studio` | Connection settings and run summary view data for the future GPUI client; library only |

Core sits below the other crates. The SDK depends on core, runtime and the default
harness; the harness depends only on core. Runtime depends only on core for its
normal build, with provider/storage and serialization dev-dependencies for its
independent-harness tests. Provider and storage adapters depend on core. The
application chooses and wires a harness; runtime accepts its `Executor` interface.
Server borrows the SDK application root and delegates execution to it. Studio
references the server's API route contract and does not write to storage.

See [CORE.md](CORE.md) for default and custom authoring paths, source migration,
and tests. [APPLICATION.md](APPLICATION.md) covers named application composition
and shared adapter state. The [OpenSpec design](../openspec/changes/harness-neutral-core/design.md)
contains package and run-sequence diagrams.

## Phase-one scope and next steps

Implemented here: independent core/default harness paths, typed application registration,
bounded Rust/Python/model/agent/tool/nested workflow graphs, explicit routes/parallel
joins, target-aware trigger dispatch, caller-scoped conversations, tool history,
explicit long-term writes, runtime users/surface accounts, SQLite/PostgreSQL state,
approval/restart inspection and caller-installed structured telemetry. See
[APPLICATION.md](APPLICATION.md) for ownership and exact public API.

The server library supplies `ApiConfig` to `app.start_api(config).await`; this starts
Axum and the configured ingress. `app.start_cli(config)` reuses the same application
for local terminal commands. The [sales app](../apps/examples/sales-agent/README.md)
shows both modes and Compose; the [workflow lab](../apps/examples/workflow-lab/README.md)
shows Python, parallel joins, a custom loop and approval across process restarts.

The default fixture still needs no credentials. Real model providers, token
streaming, cancellation, GPUI, distributed leases/workers and the managed control
plane are not implemented. SSE streams committed execution events. Process tasks
are trusted code, not a sandbox. External effects require application-enforced
idempotency or explicit reconciliation. DB adapters do not prove production
failover or arbitrary exactly-once side effects. Native Slack HTTP Events,
Socket Mode and the shared Web API reply client have local protocol coverage.
The offline example remains credential-free. Live Slack verification is pending.
MCP currently accepts a supplied narrow tool adapter, not a full protocol client.

GPUI remains the desktop direction; Studio has no native window or real API client
yet and never owns execution storage. Runtime storage contains execution payloads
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
cargo run -p agent360-sales-agent --bin sales-agent --locked -- start-cli help
cargo run -p agent360-workflow-lab --locked -- help
openspec validate --all --strict --json --no-interactive
```

`apps/server/tests/platform.rs` exercises real local HTTP/SSE, scoped dispatch,
retry tool history, routing, approval and SQLite reopen. The PostgreSQL test is
ignored unless explicitly run against a disposable instance:

```sh
AGENT360_TEST_POSTGRES='host=127.0.0.1 port=5432 user=... password=... dbname=...' \
  cargo test -p agent360-server --test platform --locked -- --ignored
```

Local tests exercise native Slack Socket Mode and HTTP fixtures. The sales Compose
stack starts the current Rust API with private PostgreSQL storage and offers an
opt-in ngrok profile for signed HTTP callbacks. See the sales README for commands.
