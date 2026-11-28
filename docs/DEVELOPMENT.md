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
reusable libraries. Only the CLI has an executable today; server and Studio are
library foundations for their future application entry points.

| Crate | Responsibility in this scaffold |
| --- | --- |
| `agent360-contracts` | Owned message/model/tool contracts, version constants, run records, storage interface and errors |
| `agent360-sdk` | Code-first agent configuration and typed tool adapter; public authoring facade |
| `agent360-harness` | Bounded synchronous model/tool loop, tool lookup and validation before invocation |
| `agent360-runtime` | Local run lifecycle around the harness; future home for durable coordination |
| `agent360-storage` | Atomic sequence-checked in-memory run snapshots and lifecycle events |
| `agent360-providers` | Deterministic echo fixture implementing the provider boundary |
| `agent360-server` | Versioned, transport-neutral run-read API facade; library only |
| `agent360-cli` | `agent360 demo` and help; composition root and end-to-end checks |
| `agent360-studio` | Connection settings and run summary view data for the future GPUI client; library only |

Contracts sit below the other crates. The SDK depends on contracts; the harness
uses the SDK and contracts. The runtime wraps the harness and accepts a storage
implementation through the public trait. Provider and storage adapters are wired
by the application, rather than selected inside the harness. Server and Studio
never need to own execution. Studio references the server's API route contract;
it does not write to storage. Splitting API DTOs into a dedicated client crate can
wait until there is a real transport.

## Phase-one scope and next steps

Implemented here: typed tool input deserialization, an owned bounded text-only
loop, a fixture adapter, local lifecycle snapshots with ordered events, and an
inspectable CLI example. Tool schemas are supplied by the author; Serde enforces
types and configured restrictions, not arbitrary JSON Schema constraints.

Phase 1 still needs a real model provider, async streaming, cancellation,
conversation persistence, model/tool traffic inspection, project scaffolding,
development hosting and the GPUI playground. The current interfaces are bootstrap
contracts and will evolve before compatibility is promised. Tests cover malformed
tool input, successful execution, failure recording, call limits and stale writes.

GPUI is the committed desktop direction. No GPUI dependency, feature switch or
window is wired yet, so the base workspace remains lightweight and builds without
platform GUI libraries. Next, add a native application entry point and an API
client; closing Studio must never own or stop server execution. The default Studio
URL is a planned local endpoint, not a running service.

The server crate does not open an HTTP listener or implement authentication, tenant
scoping or resumable streams. Waiting/approval/paused/cancelled statuses are public
vocabulary only; the runtime currently implements queued → running → succeeded or
failed. There are no workers, leases, retries, approval processing or recovery.
The in-memory store provides no disk durability or distributed coordination.
SQLite local storage and PostgreSQL server storage remain future adapters, as do
real provider integrations, workflows and the managed control plane. Lifecycle
events do not yet include model/tool transcripts. This scaffold must not host
untrusted tools or production workloads.

There are no Rig or LangChain dependencies. No cloud account is required.

## Spec-driven development

See [OPENSPEC.md](OPENSPEC.md) for OpenSpec tooling, the six shared workflow skills
used by OpenCode, and artifact validation. Project constraints are configured in
`openspec/config.yaml` at the repository root. Setup does not create a feature
proposal or imply that the product roadmap is already specified or implemented.
