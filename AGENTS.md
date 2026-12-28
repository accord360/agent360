# Agent guide

## Purpose and scope

Agent360 is a Rust-first platform for authoring, running and inspecting stateful
agents and workflows. The confirmed direction is an Agent360-owned SDK, agent execution
and runtime, with React web Studio and portable local/self-hosted/managed
execution. Do not introduce Rig or LangChain dependencies.

Read [docs/PRODUCT.md](docs/PRODUCT.md) for the product baseline and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for setup, architecture and current limits.
This repository is an initial scaffold, not the complete Phase 1 implementation.

## Required workflow for every work item

1. **Create a fresh branch from `main` before making any edits.** Run
   `git switch -c <new-branch> main` and do all work for the item on that
   branch, including documentation and OpenSpec edits.
2. **Before changing any code or tests, ensure an active OpenSpec change
   covers the work.** This applies to every code change, including bug fixes
   and refactors. Check `openspec/changes/` for a matching active change.
   Create or update the change only on the new feature branch. Create one
   if none exists, or update a related change if its scope is incomplete.
   Document the intended behavior and implementation
   tasks before editing code. Archived changes do not count. If the scope
   expands, update the active change before implementing the new scope.
3. **Complete and verify the work on the feature branch.** Check the result
   against the documented scope and run the relevant checks.
4. **Archive the completed OpenSpec change on that branch before merging.**
   Commit the archive and any resulting specification updates alongside the
   work. Never archive an unfinished change.
5. **Always create a merge commit when merging a feature branch into `main`.**
   Switch to `main` and run `git merge --no-ff <feature-branch>`. Include the
   OpenSpec archive when applicable. Fast-forward merges from feature branches
   into `main` are prohibited.

## Layout and boundaries

- `apps/examples/`: category directory; gtm-agents/ is a runnable application crate.
- `packages/adapters/`: incoming API/CLI, outgoing service clients/delivery, shared transport contracts and process startup.
- `apps/cli/` builds the `agent360` executable. `apps/studio-api/` hosts Axum, static Studio assets and the private source connector.
- `apps/studio-web/`: connection and view-data library and web UI with React, TanStack Start, Bun, Tailwind and @accord360/ui.
- `packages/`: reusable core, application, adapters, macros, SDK, runtime, storage and provider libraries. Packages must not depend on crates in `apps/`.
- `docs/`: product and development documentation; keep the root README concise.
- `.githooks/pre-commit`: repository-local formatting, lint and test checks.

Keep public contracts in agent360-core provider-independent. The application
layer composes named agents, workflows and policy through core contracts. The
Adapters own shared bootstrap (settings, storage, identity and launch) alongside
incoming API/CLI and outgoing transport startup. SDK exposes these APIs. Runtime uses core
Executor and RunStore traits without a dependency on SDK or adapters. The
SDK exposes the Application application API and authoring helpers. Keep
transport settings with adapters. Studio is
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
cargo run -p agent360-gtm-agents --locked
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
OpenAI, Anthropic and Gemini adapters now implement the
shared model interface with offline coverage; see docs/PROVIDERS.md for limits.
Model-token streaming and forced interruption of arbitrary custom code remain deferred. Root-run cancellation, deadlines and Slack Stop have initial implementations; see docs/RUN_CONTROL.md. Workflow, approval, SQLite/PostgreSQL, scoped memory and API startup
now have initial implementations; see docs/APPLICATION.md for precise limits. Public status
variants and version constants do not imply implemented workflows or stable
compatibility guarantees. Document deferred wiring and limitations explicitly;
do not present scaffolding as production durability or a completed product phase.

## OpenSpec reference

OpenSpec uses the `spec-driven` schema in `openspec/config.yaml`. Shared workflow
skills in `.agents/skills/openspec-*/` are intended for OpenCode and other clients
that discover shared agent skills; there is no tool-specific skill copy.
Read [docs/OPENSPEC.md](docs/OPENSPEC.md) for setup and workflow usage. Keep the
product baseline in docs/PRODUCT.md and general documentation in docs/; use
openspec/specs/ for accepted capability specifications and openspec/changes/ for
change artifacts. The `harness-neutral-core`, `application-registry` and `agent-platform-foundation`
changes cover core/application composition and the implemented platform foundation. These changes are archived.
See docs/ACCEPTANCE.md for live Slack verification. Read docs/APPLICATION.md for
the implemented root API and its deferred capabilities.
Use `openspec status --all --json` to inspect work and
`openspec validate --all --strict --json --no-interactive` to check artifacts.
These checks supplement, rather than replace, Rust verification.

Authoring macro implementations belong only in `packages/macros/`; reexport them
through SDK. Runtime support helpers stay in application/core/runtime as appropriate.
The GTM agents `application.rs` owns explicit registry and launch configuration; handlers
remain modular and directly testable. See docs/AUTHORING.md for supported signatures.
