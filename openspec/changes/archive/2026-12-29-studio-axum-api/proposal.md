# Proposal

## Why

Starting Studio for one example currently means understanding the repository's Compose profiles, credentials and optional Node services. A developer should be able to generate the right stack for one or more projects, review it and start it with the same Rust CLI they already use for project discovery.

## What Changes

- Move the existing `agent360` executable into `apps/cli/` as Cargo package `agent360-cli`. Keep `projects` and `sources` and add `studio setup`, `studio start`, `studio status` and `studio doctor`.
- Generate a reviewable Docker Compose file and saved selection with `agent360 studio setup [--path DIR] [--monorepo-root DIR] [--project ID]...`. In this repository, discover the single runnable example under `apps/examples/gtm-agents` without requiring a workspace manifest or a project flag. Support standalone applications and explicit multi-project selection.
- Run `agent360 studio start` to bring up the saved projects and their dependencies with Docker Compose. Report readiness and the Studio URL. Allow a subset for one launch without changing saved defaults. Keep existing hand-maintained stacks and data separate.
- Serve the React Studio UI and its same-origin HTTP and event APIs from Rust/Axum in `apps/studio-api/`. Remove JavaScript server functions, the Node gateway and the socket relay from the serving path. Keep execution and authorization in the harness.
- Replace the Node source and writer implementations with a private Rust connector. Keep read access and approved local writes independent. Ordinary setup grants no checkout write access.
- **BREAKING** for builders and operators using internal entrypoints. Build with `-p agent360-cli --bin agent360` instead of targeting the SDK package. Retire the Node entrypoints and internal RPC protocol after feature parity. Preserve user-facing Studio URLs, SDK library APIs, existing CLI commands and supported Compose profiles.

## Capabilities

### New Capabilities

- `agent360-cli` covers the single executable, subcommands, saved setup location and diagnostics.
- `studio-api` covers the Axum browser boundary, static UI, session lifecycle, scoped harness access and event streaming.

### Modified Capabilities

- `local-stack` adds project discovery, Compose generation, selected startup, persistent state and readiness alongside the existing repository profiles.
- `local-source-edits` adds the isolated Rust connector contract for approved source reads and separately authorized writes.

## Impact

The Rust workspace, SDK binary tests, Studio browser client, image builds, Compose files, CI and operator docs change. The GTM application remains the only shipped example. Multi-project acceptance uses temporary SDK fixtures. No automatic database migration, public tunnel, publication, model request or change to live Slack settings is part of setup.

## Additional migration scope

Consolidate the repository’s two Studio Compose overlays into the root stack. Give local developers a branch-scoped form to review and apply generated agent settings through the same private Rust writer. Preserve the existing creation grant separately.
