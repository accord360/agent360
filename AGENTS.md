# Agent guide

## Purpose and scope

Agent360 is a Rust-first platform for authoring, running and inspecting stateful
agents and workflows. The confirmed direction is an Agent360-owned SDK, harness
and runtime, with native GPUI Studio and portable local/self-hosted/managed
execution. Do not introduce Rig or LangChain dependencies.

Read [docs/PRODUCT.md](docs/PRODUCT.md) for the product baseline and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for setup, architecture and current limits.
This repository is an initial scaffold, not the complete Phase 1 implementation.

## Layout and boundaries

- `apps/cli/`: runnable CLI and local integration tests.
- `apps/examples/`: category directory; sales-agent/ is a runnable application crate.
- `apps/server/`: application API library with Axum startup and optional Slack transports.
- `apps/studio/`: connection and view-data library; no GPUI window yet.
- `packages/`: reusable core, SDK, harness, runtime, storage and provider libraries.
- `docs/`: product and development documentation; keep the root README concise.
- `.githooks/pre-commit`: repository-local formatting, lint and test checks.

Keep public contracts in agent360-core provider-independent. The default harness
owns Agent configuration and the model/tool loop. Runtime uses core Executor and
RunStore traits and must not depend on the SDK or default harness. The SDK
Agent360Harness owns named registrations and a shared runtime/store; CLI and
server adapters use that root. Keep transport settings with adapters. Studio is
an independent API client, not a database writer or owner of server execution.

## Development checks

Run from the repository root with a stable Rust toolchain supporting edition 2024.
The workspace has been verified with Rust 1.98.1.

```sh
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -p agent360-cli -- demo "Hello, Agent360"
```

After Rust changes, format, lint and run relevant tests. The hook runs formatting
verification, strict Clippy and workspace tests without changing or staging files:

```sh
./.githooks/pre-commit
```

Git is initialized and hooks are enabled in the initial working checkout.
For each new clone, activate them explicitly with
`git config --local core.hooksPath .githooks`. See the development guide for
prerequisites and activation details. Keep `Cargo.lock` tracked; keep credentials
and local runtime state out of source control.

## Keep implementation claims accurate

Preserve the requested task scope and update documentation when behavior changes.
The demo currently uses a deterministic fixture provider, typed echo tool and
in-memory lifecycle storage. Real model providers, model-token streaming, cancellation and GPUI integration
remain deferred. Workflow, approval, SQLite/PostgreSQL, scoped memory and API startup
now have initial implementations; see docs/APPLICATION.md for precise limits. Public status
variants and version constants do not imply implemented workflows or stable
compatibility guarantees. Document deferred wiring and limitations explicitly;
do not present scaffolding as production durability or a completed product phase.

## Spec-driven development

OpenSpec uses the `spec-driven` schema in `openspec/config.yaml`. Shared workflow
skills in `.agents/skills/openspec-*/` are intended for OpenCode and other clients
that discover shared agent skills; there is no tool-specific skill copy.
Read [docs/OPENSPEC.md](docs/OPENSPEC.md) for setup and workflow usage. Keep the
product baseline in docs/PRODUCT.md and general documentation in docs/; use
openspec/specs/ for accepted capability specifications and openspec/changes/ for
change artifacts. The `harness-neutral-core`, `application-registry` and `agent-platform-foundation`
changes cover core/application composition and the implemented platform foundation. Accepted main specs remain empty
until changes are reviewed and synced or archived. Read docs/APPLICATION.md for
the implemented root API and its deferred capabilities.
Use `openspec status --all --json` to inspect work and
`openspec validate --all --strict --json --no-interactive` to check artifacts.
These checks supplement, rather than replace, Rust verification.
