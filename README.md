# Agent360

A Rust-first agent platform with an owned harness, portable runtime direction,
and a native GPUI Studio direction. This repository is the initial compiling
scaffold; the complete platform and Phase 1 journey are not implemented yet.

## Layout

- `apps/`: CLI executable, server API foundation and Studio view-data foundation.
- `packages/`: contracts, SDK, harness, runtime, storage and provider libraries.
- `docs/`: [product design](docs/PRODUCT.md), [development guide](docs/DEVELOPMENT.md), and [OpenSpec workflow](docs/OPENSPEC.md).

## Try it

With a stable Rust toolchain supporting edition 2024, run from the repository root:

```sh
cargo run -p agent360-cli -- demo "Hello, Agent360"
./.githooks/pre-commit
```

The demo uses a deterministic provider, typed echo tool and in-memory run storage.
Real model providers, persistent recovery, HTTP serving and GPUI wiring are deferred.
No credentials, Agent360 account, Rig or LangChain dependencies are required.

## Activate commit checks

Activate the hooks for each clone from the repository root:

```sh
git config --local core.hooksPath .githooks
```

Hook activation is local to each checkout. See the
[development guide](docs/DEVELOPMENT.md) for prerequisites, workspace boundaries,
checks and remaining scope.
